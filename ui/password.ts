// 64 symbols: each random byte selects one symbol without modulo bias.
const alphabet = 'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_';

export function generatePassword(): string {
  return Array.from(crypto.getRandomValues(new Uint8Array(20)), byte => alphabet[byte & 63]).join('');
}
