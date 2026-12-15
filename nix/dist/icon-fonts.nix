{
  lib,
  fetchurl,
  runCommand,
}:

let
  materialSymbols = "https://raw.githubusercontent.com/google/material-design-icons/10ecc14790612ca8fd164e3f4ffe9c16fc50d5b7";

  fontAwesome = "https://raw.githubusercontent.com/FortAwesome/Font-Awesome/7.3.1";

  nerdFonts = "https://raw.githubusercontent.com/ryanoasis/nerd-fonts/v3.5.1/patched-fonts/NerdFontsSymbolsOnly";

  shipped = {
    "MaterialSymbolsRounded.ttf" = {
      url = "${materialSymbols}/variablefont/MaterialSymbolsRounded%5BFILL,GRAD,opsz,wght%5D.ttf";
      sha256 = "7e74e36533ccee12c2b81e75bfcf3ccf123d3bb7e7e46d65d94445f23db0c97c";
    };
    "MaterialSymbols-LICENSE.txt" = {
      url = "${materialSymbols}/LICENSE";
      sha256 = "58d1e17ffe5109a7ae296caafcadfdbe6a7d176f0bc4ab01e12a689b0499d8bd";
    };
    "FontAwesomeBrands.otf" = {
      url = "${fontAwesome}/otfs/Font%20Awesome%207%20Brands-Regular-400.otf";
      sha256 = "0d1253642b9a55347cf6f020cedf47ac770379b76dd332db91ebe99fea7a06c2";
    };
    "FontAwesome-LICENSE.txt" = {
      url = "${fontAwesome}/LICENSE.txt";
      sha256 = "20c6f40715a567c97b80f6944beb8bb325835cab47ea7dcab89ee3b8e077eced";
    };
    "SymbolsNerdFontMono.ttf" = {
      url = "${nerdFonts}/SymbolsNerdFontMono-Regular.ttf";
      sha256 = "fe471e538392f51910faab985fa8e192a39dd3426125edd15b71b3680df0e749";
    };
    "NerdFonts-LICENSE.txt" = {
      url = "${nerdFonts}/LICENSE";
      sha256 = "84a7a98c82140fb12c37fe42b93805baa16024cb3e5acc599b7ffe612c55d847";
    };
  };

  listings = {
    "MaterialSymbolsRounded.codepoints" = {
      url = "${materialSymbols}/variablefont/MaterialSymbolsRounded%5BFILL,GRAD,opsz,wght%5D.codepoints";
      sha256 = "a7404d9e5a1b63f496cf05ace45d386075886b5a7f123fba9f29527cb6006fde";
    };
    "icons.json" = {
      url = "${fontAwesome}/metadata/icons.json";
      sha256 = "8b825be9cbe4a782a18343d912d24f7332cc2e297e62d0cad2203f8f4dd6bbca";
    };
  };

  placed =
    folder: files:
    lib.concatStrings (
      lib.mapAttrsToList (name: pin: ''
        install -Dm644 ${fetchurl ({ inherit name; } // pin)} $out/${folder}/${name}
      '') files
    );
in
runCommand "rikka-icon-fonts" { } ''
  ${placed "share/rikka/fonts" shipped}
  ${placed "share/rikka/listings" listings}
''
