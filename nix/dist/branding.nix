{
  runCommand,
  grub2,
  imagemagick,
  inter,
  writeText,
}:

let
  icon = ./branding/rikka-icon.png;

  standing = ./branding/rikka-standing.png;

  logoColumns = 40;

  logoOutlineInset = 3;

  logoSpeckArea = 8;

  halfBlocks = writeText "half-blocks.awk" ''
    BEGIN { FS = "[,:() ]+" }
    /^#/ { next }
    {
      colors[$1, $2] = $6 > 0 ? $3 ";" $4 ";" $5 : ""
      if ($1 >= width) width = $1 + 1
      if ($2 >= height) height = $2 + 1
    }
    END {
      for (y = 0; y < height; y += 2) {
        line = ""
        for (x = 0; x < width; x++) {
          top = colors[x, y]
          bottom = colors[x, y + 1]
          if (top != "" && bottom != "") line = line "\033[38;2;" top ";48;2;" bottom "m▀"
          else if (top != "") line = line "\033[38;2;" top ";49m▀"
          else if (bottom != "") line = line "\033[38;2;" bottom ";49m▄"
          else line = line "\033[39;49m "
        }
        print line "\033[0m"
      }
    }
  '';

  logo = runCommand "rikka-fetch-logo" { nativeBuildInputs = [ imagemagick ]; } ''
    magick ${icon} \
      \( +clone -alpha extract -morphology Erode Disk:${toString logoOutlineInset} \) \
      -alpha off -compose CopyOpacity -composite \
      -resize ${toString logoColumns}x \
      -channel A -threshold 50% +channel \
      \( +clone -alpha extract -morphology Open Diamond:1 \
        -define connected-components:area-threshold=${toString logoSpeckArea} \
        -define connected-components:mean-color=true \
        -connected-components 8 \) \
      -alpha off -compose CopyOpacity -composite \
      -type TrueColorAlpha -depth 8 txt:- \
      | awk -f ${halfBlocks} > "$out"
  '';

  fastfetch = writeText "rikka-fastfetch.jsonc" (
    builtins.toJSON {
      "$schema" = "https://github.com/fastfetch-cli/fastfetch/raw/dev/doc/json_schema.json";
      logo = {
        type = "file-raw";
        source = "${logo}";
        padding = {
          top = 1;
          left = 1;
          right = 3;
        };
      };
      display = {
        separator = "  ";
        color = {
          keys = "blue";
          title = "blue";
        };
      };
      modules = [
        "title"
        "separator"
        "os"
        "host"
        "kernel"
        "uptime"
        "packages"
        "shell"
        "display"
        "de"
        "wm"
        "terminal"
        "cpu"
        "gpu"
        "memory"
        "disk"
        "locale"
        "break"
        "colors"
      ];
    }
  );

  splashWidth = 1920;

  splashHeight = 1080;

  splash = runCommand "rikkaos-boot-splash.png" { nativeBuildInputs = [ imagemagick ]; } ''
    magick \
      -size ${toString splashWidth}x${toString splashHeight} \
      gradient:'#2e3440-#3b4252' \
      \( ${standing} -resize x${toString (splashHeight - 120)} \) \
      -gravity east -geometry +180+0 -composite \
      -depth 8 -strip PNG24:"$out"
  '';

  bootFont = "Rikka";

  bootFontRange = "0x20-0x7e,0xa0-0x17f,0x2010-0x2027,0x2190-0x2193";

  menuTextSize = 24;

  hintTextSize = 18;

  selectionRadius = 12;

  selectionFill = "rgba(236,239,244,0.16)";

  bootTheme = writeText "rikkaos-grub-theme.txt" ''
    title-text: ""
    desktop-image: "background.png"
    desktop-image-scale-method: "crop"
    desktop-image-h-align: "right"
    desktop-color: "#2e3440"
    terminal-font: "${bootFont} Regular ${toString hintTextSize}"
    message-font: "${bootFont} Regular ${toString hintTextSize}"
    message-color: "#eceff4"

    + boot_menu {
      left = 7%
      top = 32%
      width = 38%
      height = 44%
      item_font = "${bootFont} Regular ${toString menuTextSize}"
      selected_item_font = "${bootFont} Regular ${toString menuTextSize}"
      item_color = "#d8dee9"
      selected_item_color = "#ffffff"
      item_height = 48
      item_padding = 16
      item_spacing = 0
      icon_width = 0
      icon_height = 0
      item_icon_space = 0
      item_pixmap_style = "item_*.png"
      selected_item_pixmap_style = "select_*.png"
      scrollbar = false
    }

    + label {
      id = "__timeout__"
      left = 7%
      top = 82%
      width = 50%
      height = 28
      text = "Starting in %d s"
      font = "${bootFont} Regular ${toString hintTextSize}"
      color = "#a3abbd"
    }

    + label {
      left = 7%
      top = 87%
      width = 50%
      height = 28
      text = "Enter: start    E: edit    C: command line"
      font = "${bootFont} Regular ${toString hintTextSize}"
      color = "#a3abbd"
    }
  '';

  grubTheme =
    runCommand "rikkaos-grub-theme"
      {
        nativeBuildInputs = [
          grub2
          imagemagick
        ];
      }
      ''
        mkdir "$out"
        cp ${bootTheme} "$out/theme.txt"
        cp ${splash} "$out/background.png"

        for size in ${toString menuTextSize} ${toString hintTextSize}; do
          grub-mkfont \
            --name=${bootFont} \
            --size="$size" \
            --range=${bootFontRange} \
            --output="$out/${bootFont}-$size.pf2" \
            ${inter}/share/fonts/truetype/InterVariable.ttf
        done

        r=${toString selectionRadius}
        side=$((2 * r + 1))
        magick -size "''${side}x''${side}" xc:none \
          -fill '${selectionFill}' \
          -draw "roundrectangle 0,0 $((side - 1)),$((side - 1)) $r,$r" \
          -depth 8 PNG32:select.png
        magick -size "''${side}x''${side}" xc:none -depth 8 PNG32:item.png
        while read -r piece geometry; do
          for style in select item; do
            magick "$style.png" -crop "$geometry" +repage -depth 8 PNG32:"$out/''${style}_$piece.png"
          done
        done <<EOF
        nw ''${r}x''${r}+0+0
        n 1x''${r}+''${r}+0
        ne ''${r}x''${r}+$((r + 1))+0
        w ''${r}x1+0+''${r}
        c 1x1+''${r}+''${r}
        e ''${r}x1+$((r + 1))+''${r}
        sw ''${r}x''${r}+0+$((r + 1))
        s 1x''${r}+''${r}+$((r + 1))
        se ''${r}x''${r}+$((r + 1))+$((r + 1))
        EOF
      '';
in
{
  inherit
    logo
    fastfetch
    splash
    grubTheme
    ;

  name = "RikkaOS";

  id = "rikkaos";
}
