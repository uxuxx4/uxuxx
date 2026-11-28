import os, platform, shutil, stat, subprocess, sys, tarfile, urllib.request, zipfile

def main():
    root = os.path.join(os.environ.get("XDG_CACHE_HOME", os.path.expanduser("~/.cache")), "uxuxx")
    exe = os.path.join(root, "uxuxx.exe" if os.name == "nt" else "uxuxx")
    if not os.path.exists(exe):
        system, machine = platform.system(), platform.machine().lower()
        names = {("Linux", "x86_64"): "x86_64-unknown-linux-musl.tar.gz", ("Linux", "amd64"): "x86_64-unknown-linux-musl.tar.gz", ("Linux", "aarch64"): "aarch64-unknown-linux-musl.tar.gz", ("Darwin", "x86_64"): "x86_64-apple-darwin.tar.gz", ("Darwin", "arm64"): "aarch64-apple-darwin.tar.gz", ("Windows", "amd64"): "x86_64-pc-windows-msvc.zip", ("Windows", "x86_64"): "x86_64-pc-windows-msvc.zip")
        asset = names.get((system, machine))
        if not asset: raise SystemExit("uxuxx: unsupported platform")
        repo = os.environ.get("UXUXX_REPO", "uxuxx4/uxuxx")
        os.makedirs(root, exist_ok=True)
        archive = os.path.join(root, asset)
        urllib.request.urlretrieve(f"https://github.com/{repo}/releases/latest/download/uxuxx-{asset}", archive)
        if asset.endswith(".zip"): zipfile.ZipFile(archive).extractall(root)
        else: tarfile.open(archive).extractall(root)
        os.chmod(exe, os.stat(exe).st_mode | stat.S_IXUSR)
    os.execv(exe, [exe] + sys.argv[1:])

if __name__ == "__main__": main()
