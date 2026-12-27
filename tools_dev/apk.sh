#!/bin/bash
# Packs the phone app. First run tools_dev/engine_arm.sh. Usage: apk.sh <signing key .p12> <password file> <out.apk>
# Needs: apt install aapt apksigner zipalign dalvik-exchange libandroid-23-java, and a JDK.
set -e
cd "$(dirname "$0")/.."
KEY=$1; PASS=$2; OUT=$3; W=${W:-/tmp/mob}; B=$W/apk; JAR=/usr/lib/android-sdk/platforms/android-23/android.jar
V=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1); IFS=. read -r a b c <<< "$V"; CODE=$((a*10000+b*100+c))
rm -rf $B; mkdir -p $B/{gen,cls,stub,dex/lib/arm64-v8a}
aapt2 compile --dir android/res -o $B/res.zip
aapt2 link -I $JAR --manifest android/AndroidManifest.xml --java $B/gen --min-sdk-version 26 --target-sdk-version 33 --version-code $CODE --version-name $V -o $B/base.apk $B/res.zip
J="-source 8 -target 8 -Xlint:-options -nowarn -encoding UTF-8 -bootclasspath $JAR"
javac $J -d $B/stub $(find android/stubs -name '*.java')
javac $J -classpath $B/stub -d $B/cls $(find android/src $B/gen -name '*.java')
dalvik-exchange --dex --min-sdk-version=26 --output=$B/dex/classes.dex $B/cls
cp $W/target/aarch64-unknown-linux-musl/release/vaultline $B/dex/lib/arm64-v8a/libvaultline.so
cp $B/base.apk $B/un.apk; (cd $B/dex && zip -qX -9 ../un.apk classes.dex lib/arm64-v8a/libvaultline.so)
zipalign -f -p 4 $B/un.apk $B/al.apk
apksigner sign --ks "$KEY" --ks-type PKCS12 --ks-pass "file:$PASS" --v1-signing-enabled false --v2-signing-enabled true --v3-signing-enabled true --out "$OUT" $B/al.apk
apksigner verify --min-sdk-version 26 --print-certs "$OUT" | head -3
