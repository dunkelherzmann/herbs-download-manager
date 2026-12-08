#!/bin/sh
# Makes the real archives core/tests/unpack.rs reads, with the Mac's own bsdtar and zip (and zstd, which bsdtar 3.5
# can't write). Run it on the Mac from this folder; the files it makes are kept in the repository.
set -eu
here=$(pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
cd "$work"
export COPYFILE_DISABLE=1
# No owner names in the files kept in the repository.
t() { tar --uid 0 --gid 0 --uname root --gname wheel "$@"; }

mkdir -p Album/sub
printf 'hello from the archive\n' > Album/hello.txt
printf '#!/bin/sh\necho run\n' > Album/sub/run.sh
chmod 755 Album/sub/run.sh

# Loose files at the top (they go into a folder named after the archive).
( cd Album && t --format zip -cf "$here/loose.zip" hello.txt sub )
( cd Album && t --format 7zip -cf "$here/loose.7z" hello.txt sub )
( cd Album && t -cf "$here/loose.tar" hello.txt sub )
# One folder at the top (it moves out as it is).
t -czf "$here/album.tar.gz" Album
t -cjf "$here/album.tar.bz2" Album
t -cJf "$here/album.tar.xz" Album
t -cf album.tar Album && zstd -q -f album.tar -o "$here/album.tar.zst"
t --format 7zip -cf "$here/album.7z" Album
t --format zip -cf "$here/album.zip" Album

# Passwords: AES-256 (bsdtar) and ZipCrypto (zip -P).
t --format zip --options zip:encryption=aes256 --passphrase secret -cf "$here/locked-aes.zip" Album
zip -q -r -P secret "$here/locked-zipcrypto.zip" Album

# A 7z cut in three parts. Random data so it doesn't shrink below three parts' worth.
mkdir Big
head -c 300000 /dev/urandom > Big/noise.bin
printf 'last\n' > Big/end.txt
t --format 7zip -cf big.7z Big
rm -f "$here"/big.7z.0*
split -b 120000 big.7z big.7z.
for f in big.7z.aa big.7z.ab big.7z.ac; do
  n=$(printf '%s' "$f" | sed 's/big.7z.aa/001/; s/big.7z.ab/002/; s/big.7z.ac/003/')
  mv "$f" "$here/big.7z.$n"
done
cat "$here/big.7z.001" "$here/big.7z.002" "$here/big.7z.003" | cmp - big.7z
