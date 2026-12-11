{
  description = "citemcp - local document index exposed to AI via MCP";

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
        pdfium = pkgs.pdfium;
      in
      {
        devShells.default = pkgs.mkShell {
          packages = [
            rust
            pdfium
            pkgs.sqlite
            pkgs.cargo-nextest
            pkgs.cargo-deny
            pkgs.actionlint
            pkgs.shellcheck
            pkgs.cosign
            pkgs.nodejs # for `npx @modelcontextprotocol/inspector`
          ];
          PDFIUM_DYNAMIC_LIB_PATH = "${pdfium}/lib";
          RUST_BACKTRACE = "1";
        };

        formatter = pkgs.nixpkgs-fmt;
      });
}
