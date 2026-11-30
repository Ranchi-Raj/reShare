const size = 33;
const dataLength = 64;
const correctionLength = 18;
const maskPatterns = [
  (x: number, y: number) => (x + y) % 2 === 0,
  (_x: number, y: number) => y % 2 === 0,
  (x: number) => x % 3 === 0,
  (x: number, y: number) => (x + y) % 3 === 0,
  (x: number, y: number) => (Math.floor(y / 2) + Math.floor(x / 3)) % 2 === 0,
  (x: number, y: number) => (x * y) % 2 + (x * y) % 3 === 0,
  (x: number, y: number) => ((x * y) % 2 + (x * y) % 3) % 2 === 0,
  (x: number, y: number) => ((x + y) % 2 + (x * y) % 3) % 2 === 0,
];

function multiply(left: number, right: number) {
  let product = 0;
  while (right) {
    if (right & 1) product ^= left;
    left = (left << 1) ^ (left & 128 ? 0x11d : 0);
    right >>>= 1;
  }
  return product;
}

function correction(block: number[]) {
  let polynomial = [1];
  let root = 1;
  for (let index = 0; index < correctionLength; index++) {
    const next = [...polynomial, 0];
    polynomial.forEach((coefficient, exponent) => {
      next[exponent + 1] ^= multiply(coefficient, root);
    });
    polynomial = next;
    root = multiply(root, 2);
  }
  const remainder = [...block, ...Array<number>(correctionLength).fill(0)];
  block.forEach((_, index) => {
    const factor = remainder[index];
    polynomial.forEach((coefficient, exponent) => {
      remainder[index + exponent] ^= multiply(coefficient, factor);
    });
  });
  return remainder.slice(block.length);
}

function codewords(text: string) {
  const input = new TextEncoder().encode(text);
  if (input.length > 62) throw new Error("The join address is too long for the QR code");
  const bits: number[] = [];
  function append(value: number, width: number) {
    for (let bit = width - 1; bit >= 0; bit--) bits.push((value >>> bit) & 1);
  }
  append(4, 4);
  append(input.length, 8);
  input.forEach((byte) => append(byte, 8));
  append(0, 4);
  const data: number[] = [];
  for (let index = 0; index < bits.length; index += 8) {
    data.push(bits.slice(index, index + 8).reduce((byte, bit) => (byte << 1) | bit, 0));
  }
  for (let pad = 0; data.length < dataLength; pad++) data.push(pad % 2 ? 0x11 : 0xec);
  const first = data.slice(0, 32);
  const second = data.slice(32);
  const parity = [correction(first), correction(second)];
  return [...first.flatMap((byte, index) => [byte, second[index]]), ...parity[0].flatMap((byte, index) => [byte, parity[1][index]])];
}

type Matrix = (boolean | null)[][];

function format(matrix: Matrix, mask: number) {
  let remainder = mask << 10;
  for (let bit = 14; bit >= 10; bit--) {
    if ((remainder >>> bit) & 1) remainder ^= 0x537 << (bit - 10);
  }
  const value = ((mask << 10) | remainder) ^ 0x5412;
  const bit = (index: number) => Boolean((value >>> index) & 1);
  for (let index = 0; index < 6; index++) matrix[index][8] = bit(index);
  matrix[7][8] = bit(6);
  matrix[8][8] = bit(7);
  matrix[8][7] = bit(8);
  for (let index = 9; index < 15; index++) matrix[8][14 - index] = bit(index);
  for (let index = 0; index < 8; index++) matrix[8][size - 1 - index] = bit(index);
  for (let index = 8; index < 15; index++) matrix[size - 15 + index][8] = bit(index);
  matrix[size - 8][8] = true;
}

function matrixFor(words: number[], mask: number) {
  const matrix: Matrix = Array.from({ length: size }, () => Array<null>(size).fill(null));
  for (const [centerX, centerY] of [[3, 3], [size - 4, 3], [3, size - 4]]) {
    for (let y = -4; y <= 4; y++) {
      for (let x = -4; x <= 4; x++) {
        const distance = Math.max(Math.abs(x), Math.abs(y));
        if (matrix[centerY + y]?.[centerX + x] === null) matrix[centerY + y][centerX + x] = distance !== 2 && distance !== 4;
      }
    }
  }
  for (let index = 8; index < size - 8; index++) {
    matrix[6][index] = index % 2 === 0;
    matrix[index][6] = index % 2 === 0;
  }
  for (let y = -2; y <= 2; y++) {
    for (let x = -2; x <= 2; x++) matrix[26 + y][26 + x] = Math.max(Math.abs(x), Math.abs(y)) !== 1;
  }
  format(matrix, mask);

  let offset = 0;
  let up = true;
  for (let right = size - 1; right >= 1; right -= 2) {
    if (right === 6) right = 5;
    for (let row = 0; row < size; row++) {
      const y = up ? size - 1 - row : row;
      for (const x of [right, right - 1]) {
        if (matrix[y][x] !== null) continue;
        const bit = offset < words.length * 8 && ((words[offset >>> 3] >>> (7 - offset % 8)) & 1) !== 0;
        matrix[y][x] = bit !== maskPatterns[mask](x, y);
        offset++;
      }
    }
    up = !up;
  }
  return matrix;
}

function linePenalty(line: (boolean | null)[]) {
  const bits = line.map((bit) => bit ? "1" : "0").join("");
  let result = 0;
  for (const run of bits.match(/0{5,}|1{5,}/g) ?? []) result += run.length - 2;
  const padded = "0000" + bits + "0000";
  for (let index = 0; index <= padded.length - 11; index++) {
    const pattern = padded.slice(index, index + 11);
    if (pattern === "00001011101" || pattern === "10111010000") result += 40;
  }
  return result;
}

function penalty(matrix: Matrix) {
  let result = 0;
  let dark = 0;
  for (let index = 0; index < size; index++) {
    result += linePenalty(matrix[index]) + linePenalty(matrix.map((row) => row[index]));
    for (let x = 0; x < size; x++) {
      const color = matrix[index][x];
      if (color) dark++;
      if (index > 0 && x > 0 && color === matrix[index - 1][x] && color === matrix[index][x - 1] && color === matrix[index - 1][x - 1]) result += 3;
    }
  }
  return result + Math.floor(Math.abs(dark * 20 / (size * size) - 10)) * 10;
}

// Converts the IPv4 join link to a Version 4-M QR path with a four-module quiet zone.
export function qrPath(text: string) {
  const words = codewords(text);
  let best = matrixFor(words, 0);
  let score = penalty(best);
  for (let mask = 1; mask < maskPatterns.length; mask++) {
    const candidate = matrixFor(words, mask);
    const candidateScore = penalty(candidate);
    if (candidateScore < score) {
      best = candidate;
      score = candidateScore;
    }
  }
  return best.flatMap((row, y) => row.flatMap((dark, x) => dark ? ["M" + (x + 4) + " " + (y + 4) + "h1v1h-1z"] : [])).join("");
}
