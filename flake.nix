{
  description = "docintel - local document index exposed to AI via MCP";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
    flake-utils.url = "github:numtide/flake-utils";
    rust-overlay = {
      url = "github:oxalica/rust-overlay";
      inputs.nixpkgs.follows = "nixpkgs";
    };
  };

  outputs = { self, nixpkgs, flake-utils, rust-overlay }:
    flake-utils.lib.eachDefaultSystem (system:
      let
        pkgs = import nixpkgs {
          inherit system;
          overlays = [ (import rust-overlay) ];
        };
        rust = pkgs.rust-bin.stable.latest.default.override {
          extensions = [ "rust-src" "rust-analyzer" "clippy" "rustfmt" ];
        };
        rustPlatform = pkgs.makeRustPlatform { cargo = rust; rustc = rust; };
        pdfium = pkgs.pdfium-binaries;

        docintel = rustPlatform.buildRustPackage {
          pname = "docintel";
          version = "0.1.0";
          src = ./.;
          cargoLock.lockFile = ./Cargo.lock;
          nativeBuildInputs = [ pkgs.makeWrapper ];
          postInstall = ''
            wrapProgram $out/bin/docintel \
              --set PDFIUM_DYNAMIC_LIB_PATH ${pdfium}/lib
          '';
        };

        dockerImage = pkgs.dockerTools.buildLayeredImage {
          name = "docintel";
          tag = "latest";
          contents = [ docintel pkgs.cacert ];
          config = {
            Entrypoint = [ "${docintel}/bin/docintel" ];
            Cmd = [ "/data" ];
            Env = [
              "DOCINTEL_TRANSPORT=http"
              "DOCINTEL_INDEX_DIR=/index"
            ];
            ExposedPorts."8080/tcp" = { };
            Volumes = { "/data" = { }; "/index" = { }; };
          };
        };
      in
      {
        packages = {
          default = docintel;
          inherit docintel;
        } // pkgs.lib.optionalAttrs pkgs.stdenv.isLinux {
          docker = dockerImage;
        };

        checks.default = docintel;

        devShells.default = pkgs.mkShell {
          packages = [
            rust
            pdfium
            pkgs.sqlite
            pkgs.cargo-nextest
            pkgs.cargo-deny
            pkgs.nodejs # for `npx @modelcontextprotocol/inspector`
          ];
          PDFIUM_DYNAMIC_LIB_PATH = "${pdfium}/lib";
          RUST_BACKTRACE = "1";
        };

        formatter = pkgs.nixpkgs-fmt;
      });
}
