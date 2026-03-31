let blobs = [];

while (true) {
    const size = 1024 * 1024;
    const data = new Uint8Array(size);
    blobs.push(new Blob([data]));
}