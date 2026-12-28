{
  description = "Development shell for the iroh on ESP32 workshop";

  inputs.nixpkgs.url = "github:NixOS/nixpkgs/dc6ea0273c338051f4e9a3cbfc6f6525e1a04aa0";

  outputs = { nixpkgs, ... }:
    let
      inherit (nixpkgs) lib;

      devShell = system:
        let
          pkgs = nixpkgs.legacyPackages.${system};
          # Same major version as the esp-clang that ESP-IDF uses.
          llvm = pkgs.llvmPackages_19;

          tools = pkgs: with pkgs; [
            rustup
            gnumake
            cmake
            ninja
            pkg-config
            git
            python312
            nodejs_22
            espflash
            ldproxy
            wasm-bindgen-cli_0_2_126
          ];

          env = {
            # For bindgen in the esp-idf-sys build.
            LIBCLANG_PATH = "${llvm.libclang.lib}/lib";
            # For ring's C code in the web pages. Unwrapped, because the Nix
            # wrapper adds hardening flags that WebAssembly doesn't support.
            CC_wasm32_unknown_unknown = "${llvm.clang-unwrapped}/bin/clang";
            AR_wasm32_unknown_unknown = "${llvm.llvm}/bin/llvm-ar";
            # The unwrapped clang doesn't find its own headers by itself.
            CFLAGS_wasm32_unknown_unknown =
              "-resource-dir=${llvm.libclang.lib}/lib/clang/${lib.versions.major llvm.libclang.version}";
          };
        in
        if pkgs.stdenv.isLinux then
        # ESP-IDF downloads prebuilt compilers that expect a conventional Linux
        # filesystem, which NixOS doesn't have. So the shell is an FHS
        # environment.
          (pkgs.buildFHSEnv {
            name = "iroh-esp32";
            targetPkgs = pkgs: tools pkgs ++ (with pkgs; [
              gcc
              udev
              udev.dev
              # Libraries for the downloaded ESP-IDF tools.
              stdenv.cc.cc.lib
              zlib
              libxml2
              libusb1
            ]);
            profile = lib.concatLines
              (lib.mapAttrsToList (name: value: "export ${name}=${lib.escapeShellArg value}") env);
            runScript = "bash";
          }).env
        else
          pkgs.mkShell (env // { packages = tools pkgs; });
    in
    {
      devShells = lib.genAttrs
        [ "x86_64-linux" "aarch64-linux" "x86_64-darwin" "aarch64-darwin" ]
        (system: { default = devShell system; });
    };
}
