"""Build with the Android command-line tools, JDK 17 and Node. No upload step."""
import os,subprocess,shutil,sys,zipfile,json,pathlib
from pathlib import Path
os.chdir(Path(__file__).resolve().parents[1])
sdk=Path(os.environ.get("ANDROID_HOME","release/android-tools"))
tools=Path(os.environ.get("STILLWAVE_BUILD_TOOLS",sdk/"build-tools/35.0.0"))
jar=Path(os.environ.get("STILLWAVE_ANDROID_JAR",sdk/"platforms/android-35/android.jar"))
java=Path(os.environ["JAVA_HOME"])/"bin"
out=Path("release/android")
version=json.loads(Path("package.json").read_text())["version"]
def run(*a):
    subprocess.run([str(x) for x in a],check=True)
if not (jar.is_file() and (tools/"lib/d8.jar").is_file()):sys.exit("Set ANDROID_HOME to an SDK with platform and build-tools 35")
if out.exists():shutil.rmtree(out)
out.mkdir(parents=True)
for sub in ("classes","dex","generated"):(out/sub).mkdir()
run("node","node_modules/vite/bin/vite.js","build","android/ui","--outDir", (out/"assets").resolve(),"--target","chrome105")
run("node","-e","require('sharp')('icon.png').resize(192,192).png().toFile('android/res/mipmap-xxxhdpi/launcher.png')")
run(tools/"aapt2","compile","--dir","android/res","-o",out/"res.zip")
run(tools/"aapt2","link","-I",jar,"--manifest","android/AndroidManifest.xml","--java",out/"generated","-A",out/"assets","-o",out/"base.apk",out/"res.zip")
run(java/"javac","-encoding","UTF-8","--release","8","-cp",jar,"-d",out/"classes",*Path("android/src").glob("*.java"),*(out/"generated").rglob("*.java"))
run(java/"jar","cf",out/"app.jar","-C",out/"classes",".")
run(java/"java","-cp",tools/"lib/d8.jar","com.android.tools.r8.D8","--min-api","26","--lib",jar,"--output",out/"dex",out/"app.jar")
with zipfile.ZipFile(out/"base.apk","a") as apk: apk.write(out/"dex/classes.dex","classes.dex")
run(tools/"zipalign","-f","4",out/"base.apk",out/"aligned.apk")
apk=Path("release")/("Stillwave-"+version+"-android.apk")
signer=[java/"java","-jar",tools/"lib/apksigner.jar"]
run(*signer,"sign","--ks",os.environ["SW_KEYSTORE"],"--ks-key-alias","stillwave","--ks-pass","env:SW_KEY_PASS","--v4-signing-enabled","false","--out",apk,out/"aligned.apk")
run(*signer,"verify","--verbose","--print-certs",apk)
print(apk)
