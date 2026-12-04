export function conservativeCleanup(input: string) {
  return input
    .replace(/^\uFEFF/, '')
    .replace(/\0/g, '�')
    .replace(/\r\n/g, '\n')
    .replace(/\r/g, '\n')
    .split('\n')
    .map((line) => line.replace(/[\t ]+$/g, ''))
    .join('\n')
    .replace(/\n{3,}/g, '\n\n')
    .replace(/\s+$/u, '')
    .concat('\n')
}

export function needsCleanup(input: string) {
  return input.length > 0 && conservativeCleanup(input) !== input
}
