{
  description = "Kumo Android (Kotlin/Compose + Rust kumo-core + LiteRT-LM + llama-cpp-2) dev environment";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-26.11";
  };

  outputs = { self, nixpkgs }:
    let
      system = "x86_64-linux";
      pkgs = import nixpkgs {
        inherit system;
        config = {
          allowUnfree = true;
          android_sdk.accept_license = true;
        };
      };

      buildToolsVersion = "35.0.0";
      ndkVersion = "27.2.12479018";

      androidComposition = pkgs.androidenv.composeAndroidPackages {
        platformVersions = [ "35" ];
        buildToolsVersions = [ buildToolsVersion ];
        includeNDK = true;
        ndkVersions = [ ndkVersion ];
        includeEmulator = false;
        includeSystemImages = false;
      };

      androidSdk = "${androidComposition.androidsdk}/libexec/android-sdk";
      androidNdk = "${androidSdk}/ndk/${ndkVersion}";
    in
    {
      devShells.${system}.default = pkgs.mkShell {
        buildInputs = with pkgs; [
          androidComposition.androidsdk
          jdk21
          gradle
          rustup
          cargo-ndk
          cmake
          ninja
          pkg-config
          shaderc
          spirv-headers
          vulkan-headers
          vulkan-loader
          llvmPackages.libclang
          imagemagick
          python3
          git
        ];

        ANDROID_HOME = androidSdk;
        ANDROID_SDK_ROOT = androidSdk;
        ANDROID_NDK_HOME = androidNdk;
        ANDROID_NDK_ROOT = androidNdk;
        JAVA_HOME = "${pkgs.jdk21}";
        LIBCLANG_PATH = "${pkgs.llvmPackages.libclang.lib}/lib";
        VULKAN_INCLUDE_DIR = "${pkgs.vulkan-headers}/include";
        VULKAN_GLSLC = "${pkgs.shaderc.bin}/bin/glslc";
        SPIRV_HEADERS_DIR = "${pkgs.spirv-headers}/share/cmake/SPIRV-Headers";
        SPIRV_HEADERS_INCLUDE_DIR = "${pkgs.spirv-headers}/include";
        GRADLE_OPTS = "-Dorg.gradle.project.android.aapt2FromMavenOverride=${androidSdk}/build-tools/${buildToolsVersion}/aapt2";

        shellHook = ''
          export PATH="$ANDROID_HOME/platform-tools:$ANDROID_HOME/build-tools/${buildToolsVersion}:$HOME/.cargo/bin:$PATH"
        '';
      };
    };
}
