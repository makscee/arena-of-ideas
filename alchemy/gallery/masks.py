import struct, zlib

def png(alpha):
    """A white picture of 128 by 128 with this alpha."""
    rows = b''.join(b'\0' + b''.join(b'\xff' + alpha[y * 128 + x:y * 128 + x + 1] for x in range(128)) for y in range(128))
    chunk = lambda t, d: struct.pack('>I', len(d)) + t + d + struct.pack('>I', zlib.crc32(t + d))
    return b'\x89PNG\r\n\x1a\n' + chunk(b'IHDR', struct.pack('>IIBBBBB', 128, 128, 8, 4, 0, 0, 0)) + chunk(b'IDAT', zlib.compress(rows, 9)) + chunk(b'IEND', b'')
