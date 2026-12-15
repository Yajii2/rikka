{
  steam,
  writeShellScript,
  runCommand,
}:

let
  host = steam.buildRuntimeEnv {
    pname = "rikka-wine-host";
    version = "1";
    extraPkgs = pkgs: [ pkgs.mangohud ];
    privateTmp = false;
    dieWithParent = false;
    runScript = writeShellScript "rikka-wine-host" ''
      exec "$@"
    '';
  };
in
runCommand "rikka-wine-runtime" { } ''
  mkdir -p "$out/lib/rikka-wine"
  ln -s ${host}/bin/rikka-wine-host "$out/lib/rikka-wine/host"
''
