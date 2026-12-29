// Same public key as the updater, without invoking the file being checked.
import { createHash, createPublicKey, verify } from 'node:crypto';
import { readFileSync } from 'node:fs';

const pubkey = readFileSync('app/src/host/renew.rs', 'utf8').match(/const KEY: &str = "([^"]+)"/)[1];
const publicLines = Buffer.from(pubkey, 'base64').toString('utf8').trim().split(/\r?\n/);
const publicBytes = Buffer.from(publicLines[1], 'base64');
const key = createPublicKey({ key: Buffer.concat([Buffer.from('302a300506032b6570032100', 'hex'), publicBytes.subarray(10)]), format: 'der', type: 'spki' });

export function verifyUpdate(bytes, encoded, platform) {
  const lines = Buffer.from(encoded, 'base64').toString('utf8').trim().split(/\r?\n/);
  const signature = Buffer.from(lines[1], 'base64');
  const algorithm = signature.subarray(0, 2).toString();
  if (!['Ed', 'ED'].includes(algorithm) || !signature.subarray(2, 10).equals(publicBytes.subarray(2, 10))) throw new Error('Unsupported signature/key ID');
  const payload = algorithm === 'ED' ? createHash('blake2b512').update(bytes).digest() : bytes;
  if (!verify(null, payload, key, signature.subarray(10))) throw new Error(`Invalid signature for ${platform}`);
  const comment = lines[2]?.replace(/^trusted comment: /, '');
  if (!comment || !verify(null, Buffer.concat([signature.subarray(10), Buffer.from(comment)]), key, Buffer.from(lines[3], 'base64'))) throw new Error('Signature comment invalid');
}
