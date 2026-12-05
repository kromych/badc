// Client-side cryptographic code signing using the native Web Crypto API.
// Supports:
//   - Mach-O 64-bit CMS signing (macOS executables, .dylib, .bundle)
//   - PE32+ Authenticode signing (Windows .exe, .dll, .sys, .efi)
//   - Generating fresh self-signed RSA-2048 X.509 v3 code-signing cert+key pairs
//   - Importing existing PEM certificates + PKCS#8 / PKCS#1 private keys (RSA or ECDSA P-256/P-384)
// Private keys stay strictly in memory and are never persisted or shared.

const encoder = new TextEncoder();
const decoder = new TextDecoder("utf-8", { fatal: false });

// --- OIDs ---
const OID_RSA_ENCRYPTION = "1.2.840.113549.1.1.1";
const OID_SHA256_WITH_RSA = "1.2.840.113549.1.1.11";
const OID_EC_PUBLIC_KEY = "1.2.840.10045.2.1";
const OID_ECDSA_WITH_SHA256 = "1.2.840.10045.4.3.2";
const OID_ECDSA_WITH_SHA384 = "1.2.840.10045.4.3.3";
const OID_SECP256R1 = "1.2.840.10045.3.1.7";
const OID_SECP384R1 = "1.3.132.0.34";
const OID_SHA256 = "2.16.840.1.101.3.4.2.1";
const OID_SHA384 = "2.16.840.1.101.3.4.2.2";
const OID_PKCS7_DATA = "1.2.840.113549.1.7.1";
const OID_PKCS7_SIGNED_DATA = "1.2.840.113549.1.7.2";
const OID_CONTENT_TYPE = "1.2.840.113549.1.9.3";
const OID_MESSAGE_DIGEST = "1.2.840.113549.1.9.4";
const OID_SIGNING_TIME = "1.2.840.113549.1.9.5";
const OID_COMMON_NAME = "2.5.4.3";
const OID_ORG_NAME = "2.5.4.10";
const OID_KEY_USAGE = "2.5.29.15";
const OID_BASIC_CONSTRAINTS = "2.5.29.19";
const OID_EXT_KEY_USAGE = "2.5.29.37";
const OID_SUBJECT_KEY_ID = "2.5.29.14";
const OID_KP_CODE_SIGNING = "1.3.6.1.5.5.7.3.3";
const OID_APPLE_CDHASHES = "1.2.840.113635.100.9.1";
const OID_APPLE_CDHASHES2 = "1.2.840.113635.100.9.2";
const OID_SPC_INDIRECT_DATA = "1.3.6.1.4.1.311.2.1.4";
const OID_SPC_SP_OPUS_INFO = "1.3.6.1.4.1.311.2.1.12";
const OID_SPC_PE_IMAGE_DATA = "1.3.6.1.4.1.311.2.1.15";

export const SIGNABLE_BINARY_KINDS = new Set([
  "exe",
  "shared",
  "macos-bundle",
  "win-gui",
  "win-driver",
  "win-native",
  "efi-app",
  "efi-boot",
  "efi-runtime",
  "efi-rom",
]);

export function signingKindFor(target, binaryKind) {
  if (!SIGNABLE_BINARY_KINDS.has(binaryKind)) return null;
  if (target === "macos-aarch64") return "macho";
  if (target === "windows-x64" || target === "windows-arm64") return "pe";
  return null;
}

// --- Byte helpers ---
function concat(...arrays) {
  let total = 0;
  for (const a of arrays) total += a.length;
  const out = new Uint8Array(total);
  let off = 0;
  for (const a of arrays) {
    out.set(a, off);
    off += a.length;
  }
  return out;
}

function compareBytes(a, b) {
  const len = Math.min(a.length, b.length);
  for (let i = 0; i < len; i++) {
    if (a[i] !== b[i]) return a[i] - b[i];
  }
  return a.length - b.length;
}

function toBase64(bytes) {
  let bin = "";
  const chunk = 0x4000;
  for (let i = 0; i < bytes.length; i += chunk) {
    bin += String.fromCharCode.apply(null, bytes.subarray(i, i + chunk));
  }
  return btoa(bin);
}

const MAX_PEM_TEXT_LEN = 128 * 1024;
const utf16BeDecoder = new TextDecoder("utf-16be", { fatal: false });

function fromBase64(b64) {
  let bin;
  try {
    bin = atob(b64);
  } catch {
    throw new Error("invalid base64 data in PEM block");
  }
  const out = new Uint8Array(bin.length);
  for (let i = 0; i < bin.length; i++) out[i] = bin.charCodeAt(i);
  return out;
}

export function toPem(label, der) {
  const b64 = toBase64(der);
  const lines = [];
  for (let i = 0; i < b64.length; i += 64) {
    lines.push(b64.slice(i, i + 64));
  }
  return `-----BEGIN ${label}-----\n${lines.join("\n")}\n-----END ${label}-----\n`;
}

function parsePemBlocks(text) {
  const blocks = [];
  const re = /-----BEGIN ([A-Z0-9 ]+)-----([\s\S]*?)-----END \1-----/g;
  let m;
  while ((m = re.exec(text)) !== null) {
    const label = m[1].trim();
    const b64 = m[2].replace(/\s+/g, "");
    if (!b64) continue;
    blocks.push({ label, der: fromBase64(b64) });
  }
  return blocks;
}

// --- Minimal ASN.1 DER encoder ---
function derLen(len) {
  if (len < 0x80) return new Uint8Array([len]);
  const bytes = [];
  let n = len;
  while (n > 0) {
    bytes.unshift(n & 0xff);
    n >>>= 8;
  }
  return new Uint8Array([0x80 | bytes.length, ...bytes]);
}

function derTlv(tag, ...parts) {
  const body = parts.length === 1 ? parts[0] : concat(...parts);
  return concat(new Uint8Array([tag]), derLen(body.length), body);
}

function derSeq(...items) {
  return derTlv(0x30, ...items);
}

function derSet(...items) {
  const sorted = [...items].sort(compareBytes);
  return derTlv(0x31, ...sorted);
}

function derExplicit(tagNum, ...items) {
  return derTlv(0xa0 | tagNum, ...items);
}

function derImplicit(tagNum, constructed, ...items) {
  return derTlv((constructed ? 0xa0 : 0x80) | tagNum, ...items);
}

function derNull() {
  return new Uint8Array([0x05, 0x00]);
}

function derInt(value) {
  let bytes;
  if (typeof value === "number") {
    if (value === 0) {
      bytes = new Uint8Array([0]);
    } else {
      const tmp = [];
      let n = value;
      while (n > 0) {
        tmp.unshift(n & 0xff);
        n = Math.floor(n / 256);
      }
      if (tmp[0] & 0x80) tmp.unshift(0);
      bytes = new Uint8Array(tmp);
    }
  } else {
    // Unsigned big-endian Uint8Array
    if (value.length === 0) {
      bytes = new Uint8Array([0]);
    } else {
      let start = 0;
      while (start < value.length - 1 && value[start] === 0) start++;
      const trimmed = value.subarray(start);
      bytes = trimmed[0] & 0x80 ? concat(new Uint8Array([0]), trimmed) : trimmed;
    }
  }
  return derTlv(0x02, bytes);
}

function derBitString(bytes, unusedBits = 0) {
  return derTlv(0x03, new Uint8Array([unusedBits]), bytes);
}

function derOctetString(bytes) {
  return derTlv(0x04, bytes);
}

function derUtf8String(str) {
  return derTlv(0x0c, encoder.encode(str));
}

function derOid(oidStr) {
  const arcs = oidStr.split(".").map((s) => Number(s));
  const out = [arcs[0] * 40 + arcs[1]];
  for (let i = 2; i < arcs.length; i++) {
    let v = arcs[i];
    if (v === 0) {
      out.push(0);
      continue;
    }
    const enc = [];
    while (v > 0) {
      enc.unshift(v & 0x7f);
      v = Math.floor(v / 128);
    }
    for (let j = 0; j < enc.length - 1; j++) enc[j] |= 0x80;
    out.push(...enc);
  }
  return derTlv(0x06, new Uint8Array(out));
}

function derTime(date) {
  const pad2 = (n) => String(n).padStart(2, "0");
  const fullYear = date.getUTCFullYear();
  const rest =
    pad2(date.getUTCMonth() + 1) +
    pad2(date.getUTCDate()) +
    pad2(date.getUTCHours()) +
    pad2(date.getUTCMinutes()) +
    pad2(date.getUTCSeconds()) +
    "Z";
  // RFC 5280 section 4.1.2.5: UTCTime (0x17) for 1950..2049, GeneralizedTime (0x18) for >= 2050.
  if (fullYear >= 1950 && fullYear < 2050) {
    return derTlv(0x17, encoder.encode(pad2(fullYear % 100) + rest));
  }
  return derTlv(0x18, encoder.encode(String(fullYear).padStart(4, "0") + rest));
}

function derAlgId(oid, includeNull = true) {
  return includeNull ? derSeq(derOid(oid), derNull()) : derSeq(derOid(oid));
}

// --- Minimal ASN.1 DER reader (strict bounds-checked) ---
function readTlv(buf, offset) {
  if (offset >= buf.length) throw new Error("truncated ASN.1 DER");
  const tag = buf[offset];
  let pos = offset + 1;
  if (pos >= buf.length) throw new Error("truncated ASN.1 length");
  let len = buf[pos++];
  if (len & 0x80) {
    const nBytes = len & 0x7f;
    if (nBytes === 0 || nBytes > 4 || pos + nBytes > buf.length) {
      throw new Error("unsupported or invalid ASN.1 length");
    }
    len = 0;
    for (let i = 0; i < nBytes; i++) {
      len = len * 256 + buf[pos++];
    }
  }
  const end = pos + len;
  if (len < 0 || end < pos || end > buf.length) throw new Error("ASN.1 element exceeds buffer");
  return {
    tag,
    start: offset,
    headerLen: pos - offset,
    valueStart: pos,
    end,
    raw: buf.subarray(offset, end),
    value: buf.subarray(pos, end),
  };
}

function readChildren(buf, tlv) {
  const out = [];
  let pos = tlv.valueStart;
  while (pos < tlv.end) {
    const child = readTlv(buf, pos);
    out.push(child);
    pos = child.end;
  }
  return out;
}

function decodeOid(value) {
  if (value.length === 0) return "";
  const first = value[0];
  const arcs = [Math.floor(first / 40), first % 40];
  let cur = 0;
  for (let i = 1; i < value.length; i++) {
    const b = value[i];
    cur = cur * 128 + (b & 0x7f);
    if ((b & 0x80) === 0) {
      arcs.push(cur);
      cur = 0;
    }
  }
  return arcs.join(".");
}

function extractCommonName(nameBuf, nameTlv) {
  for (const rdn of readChildren(nameBuf, nameTlv)) {
    if (rdn.tag !== 0x31) continue;
    for (const atv of readChildren(nameBuf, rdn)) {
      if (atv.tag !== 0x30) continue;
      const parts = readChildren(nameBuf, atv);
      if (parts.length >= 2 && parts[0].tag === 0x06 && decodeOid(parts[0].value) === OID_COMMON_NAME) {
        return parts[1].tag === 0x1e
          ? utf16BeDecoder.decode(parts[1].value)
          : decoder.decode(parts[1].value);
      }
    }
  }
  return "";
}

function parseCertificateDer(certDer) {
  const root = readTlv(certDer, 0);
  if (root.tag !== 0x30) throw new Error("certificate is not an ASN.1 SEQUENCE");
  const top = readChildren(certDer, root);
  if (top.length < 3 || top[0].tag !== 0x30) throw new Error("invalid X.509 certificate structure");
  const tbs = readChildren(certDer, top[0]);

  let idx = 0;
  // Optional version [0] EXPLICIT
  if (tbs[idx]?.tag === 0xa0) idx++;
  const serial = tbs[idx++];
  idx++; // signature alg
  const issuer = tbs[idx++];
  idx++; // validity
  const subject = tbs[idx++];
  const spki = tbs[idx++];

  if (!serial || serial.tag !== 0x02) throw new Error("missing certificate serialNumber");
  if (!issuer || issuer.tag !== 0x30) throw new Error("missing certificate issuer");
  if (!subject || subject.tag !== 0x30) throw new Error("missing certificate subject");
  if (!spki || spki.tag !== 0x30) throw new Error("missing certificate SubjectPublicKeyInfo");

  const spkiParts = readChildren(certDer, spki);
  if (!spkiParts[0] || spkiParts[0].tag !== 0x30) {
    throw new Error("malformed certificate SubjectPublicKeyInfo");
  }
  const algSeq = readChildren(certDer, spkiParts[0]);
  if (!algSeq[0] || algSeq[0].tag !== 0x06) {
    throw new Error("missing certificate key algorithm OID");
  }
  const algOid = decodeOid(algSeq[0].value);
  let keyType;
  let namedCurve = null;
  if (algOid === OID_RSA_ENCRYPTION) {
    keyType = "rsa";
  } else if (algOid === OID_EC_PUBLIC_KEY) {
    keyType = "ecdsa";
    const curveOid = algSeq[1]?.tag === 0x06 ? decodeOid(algSeq[1].value) : "";
    if (curveOid === OID_SECP256R1) namedCurve = "P-256";
    else if (curveOid === OID_SECP384R1) namedCurve = "P-384";
    else throw new Error(`unsupported EC curve OID ${curveOid} (supported: P-256, P-384)`);
  } else {
    throw new Error(`unsupported certificate key algorithm OID ${algOid} (supported: RSA, ECDSA P-256/P-384)`);
  }

  return {
    der: certDer,
    serialRaw: serial.raw,
    issuerRaw: issuer.raw,
    spkiRaw: spki.raw,
    cn: extractCommonName(certDer, subject) || "(unnamed certificate)",
    keyType,
    namedCurve,
  };
}

// Convert WebCrypto ECDSA IEEE P1363 signature (r || s) into ASN.1 DER SEQUENCE { r, s }.
function p1363ToDerSig(rawSig) {
  if (rawSig.length === 0 || rawSig.length % 2 !== 0) {
    throw new Error("unexpected ECDSA signature length");
  }
  const half = rawSig.length / 2;
  const r = rawSig.subarray(0, half);
  const s = rawSig.subarray(half);
  return derSeq(derInt(r), derInt(s));
}

async function sha256(data) {
  return new Uint8Array(await crypto.subtle.digest("SHA-256", data));
}

async function sha384(data) {
  return new Uint8Array(await crypto.subtle.digest("SHA-384", data));
}

async function signBytes(identity, data) {
  if (identity.keyType === "rsa") {
    return new Uint8Array(
      await crypto.subtle.sign({ name: "RSASSA-PKCS1-v1_5" }, identity.privateKey, data)
    );
  }
  const hashName = identity.namedCurve === "P-384" ? "SHA-384" : "SHA-256";
  const raw = new Uint8Array(
    await crypto.subtle.sign({ name: "ECDSA", hash: hashName }, identity.privateKey, data)
  );
  return p1363ToDerSig(raw);
}

// --- Self-signed X.509 v3 Code Signing Identity Generation ---
export async function generateSelfSignedIdentity(commonName = "badc Playground Code Signing") {
  const cn = (commonName || "badc Playground Code Signing").trim().slice(0, 64) || "badc Playground Code Signing";
  const keyPair = await crypto.subtle.generateKey(
    {
      name: "RSASSA-PKCS1-v1_5",
      modulusLength: 2048,
      publicExponent: new Uint8Array([1, 0, 1]),
      hash: "SHA-256",
    },
    true,
    ["sign", "verify"]
  );

  const spkiDer = new Uint8Array(await crypto.subtle.exportKey("spki", keyPair.publicKey));
  const pkcs8Der = new Uint8Array(await crypto.subtle.exportKey("pkcs8", keyPair.privateKey));

  // Random positive 16-byte serial number.
  const serialBytes = new Uint8Array(16);
  crypto.getRandomValues(serialBytes);
  serialBytes[0] = (serialBytes[0] & 0x3f) | 0x40;

  // SubjectKeyIdentifier = SHA-256(subjectPublicKey BIT STRING payload)[0..20]
  const spkiTlv = readTlv(spkiDer, 0);
  const spkiChildren = readChildren(spkiDer, spkiTlv);
  const pubKeyBits = spkiChildren[1].value.subarray(1); // skip unused-bits byte
  const skiHash = (await sha256(pubKeyBits)).subarray(0, 20);

  const name = derSeq(
    derSet(derSeq(derOid(OID_COMMON_NAME), derUtf8String(cn))),
    derSet(derSeq(derOid(OID_ORG_NAME), derUtf8String("badc playground")))
  );

  const now = Date.now();
  const notBefore = new Date(now - 5 * 60 * 1000);
  const notAfter = new Date(now + 365 * 24 * 60 * 60 * 1000);

  const extensions = derSeq(
    // BasicConstraints (critical): CA:FALSE
    derSeq(derOid(OID_BASIC_CONSTRAINTS), new Uint8Array([0x01, 0x01, 0xff]), derOctetString(derSeq())),
    // KeyUsage (critical): digitalSignature (bit 0)
    derSeq(
      derOid(OID_KEY_USAGE),
      new Uint8Array([0x01, 0x01, 0xff]),
      derOctetString(derBitString(new Uint8Array([0x80]), 7))
    ),
    // ExtendedKeyUsage: id-kp-codeSigning
    derSeq(derOid(OID_EXT_KEY_USAGE), derOctetString(derSeq(derOid(OID_KP_CODE_SIGNING)))),
    // SubjectKeyIdentifier
    derSeq(derOid(OID_SUBJECT_KEY_ID), derOctetString(derOctetString(skiHash)))
  );

  const tbsCert = derSeq(
    derExplicit(0, derInt(2)), // v3
    derInt(serialBytes),
    derAlgId(OID_SHA256_WITH_RSA, true),
    name,
    derSeq(derTime(notBefore), derTime(notAfter)),
    name,
    spkiDer,
    derExplicit(3, extensions)
  );

  const sig = new Uint8Array(
    await crypto.subtle.sign({ name: "RSASSA-PKCS1-v1_5" }, keyPair.privateKey, tbsCert)
  );
  const certDer = derSeq(tbsCert, derAlgId(OID_SHA256_WITH_RSA, true), derBitString(sig, 0));
  const parsed = parseCertificateDer(certDer);

  return {
    source: "self-signed",
    cn: parsed.cn,
    keyType: "rsa",
    namedCurve: null,
    keyLabel: "RSA-2048",
    privateKey: keyPair.privateKey,
    cert: parsed,
    chain: [],
    certPem: toPem("CERTIFICATE", certDer),
    keyPem: toPem("PRIVATE KEY", pkcs8Der),
  };
}

// --- Existing Key + Certificate Import (PEM) ---
export async function importPemIdentity(certPemText, keyPemText) {
  if (
    typeof certPemText !== "string" ||
    typeof keyPemText !== "string" ||
    certPemText.length > MAX_PEM_TEXT_LEN ||
    keyPemText.length > MAX_PEM_TEXT_LEN
  ) {
    throw new Error("PEM input is missing or exceeds 128 KiB");
  }
  const certBlocks = parsePemBlocks(certPemText).filter((b) => b.label === "CERTIFICATE");
  if (certBlocks.length === 0) {
    throw new Error("no -----BEGIN CERTIFICATE----- block found");
  }
  const leaf = parseCertificateDer(certBlocks[0].der);
  const chain = certBlocks.slice(1).map((b) => {
    const tlv = readTlv(b.der, 0);
    if (tlv.tag !== 0x30) throw new Error("malformed certificate in chain");
    return b.der;
  });

  const keyBlocks = parsePemBlocks(keyPemText);
  const keyBlock = keyBlocks.find(
    (b) => b.label === "PRIVATE KEY" || b.label === "RSA PRIVATE KEY"
  );
  if (!keyBlock) {
    throw new Error(
      "no supported private key found (expected -----BEGIN PRIVATE KEY----- PKCS#8 or -----BEGIN RSA PRIVATE KEY----- PKCS#1; encrypted keys must be decrypted locally first)"
    );
  }

  let pkcs8Der = keyBlock.der;
  if (keyBlock.label === "RSA PRIVATE KEY") {
    if (leaf.keyType !== "rsa") {
      throw new Error("RSA private key does not match non-RSA certificate");
    }
    pkcs8Der = derSeq(derInt(0), derAlgId(OID_RSA_ENCRYPTION, true), derOctetString(keyBlock.der));
  }

  let privateKey;
  let verifyKey;
  let keyLabel;
  if (leaf.keyType === "rsa") {
    const alg = { name: "RSASSA-PKCS1-v1_5", hash: "SHA-256" };
    privateKey = await crypto.subtle.importKey("pkcs8", pkcs8Der, alg, false, ["sign"]);
    verifyKey = await crypto.subtle.importKey("spki", leaf.spkiRaw, alg, false, ["verify"]);
    const bits = verifyKey.algorithm?.modulusLength || 2048;
    keyLabel = `RSA-${bits}`;
  } else {
    const alg = { name: "ECDSA", namedCurve: leaf.namedCurve };
    privateKey = await crypto.subtle.importKey("pkcs8", pkcs8Der, alg, false, ["sign"]);
    verifyKey = await crypto.subtle.importKey("spki", leaf.spkiRaw, alg, false, ["verify"]);
    keyLabel = `ECDSA ${leaf.namedCurve}`;
  }

  // Verify that the private key matches the certificate's public key.
  const probe = new Uint8Array([0x62, 0x61, 0x64, 0x63, 0x2d, 0x73, 0x69, 0x67, 0x6e]);
  const verifyAlg =
    leaf.keyType === "rsa"
      ? { name: "RSASSA-PKCS1-v1_5" }
      : { name: "ECDSA", hash: leaf.namedCurve === "P-384" ? "SHA-384" : "SHA-256" };
  const probeSig = await crypto.subtle.sign(verifyAlg, privateKey, probe);
  const matched = await crypto.subtle.verify(verifyAlg, verifyKey, probeSig, probe);
  if (!matched) {
    throw new Error("private key does not match the provided certificate");
  }

  return {
    source: "existing",
    cn: leaf.cn,
    keyType: leaf.keyType,
    namedCurve: leaf.namedCurve,
    keyLabel,
    privateKey,
    cert: leaf,
    chain,
    certPem: certPemText,
    keyPem: null,
  };
}

// --- CMS / PKCS#7 SignedData builder ---
async function buildCmsSignedData({
  identity,
  contentTypeOid,
  encapContent, // null for detached (Mach-O), or DER value bytes wrapped in [0] EXPLICIT for attached (PE)
  digestBytes,
  extraAttrs = [],
  signingTime = new Date(),
  useSha384 = false,
}) {
  const digestOid = useSha384 ? OID_SHA384 : OID_SHA256;
  const sigAlg =
    identity.keyType === "rsa"
      ? derAlgId(OID_RSA_ENCRYPTION, true)
      : derAlgId(useSha384 ? OID_ECDSA_WITH_SHA384 : OID_ECDSA_WITH_SHA256, false);

  const attrs = [
    derSeq(derOid(OID_CONTENT_TYPE), derSet(derOid(contentTypeOid))),
    derSeq(derOid(OID_MESSAGE_DIGEST), derSet(derOctetString(digestBytes))),
    ...extraAttrs,
  ];
  if (signingTime) {
    attrs.push(derSeq(derOid(OID_SIGNING_TIME), derSet(derTime(signingTime))));
  }

  // Per RFC 5652 section 5.4, compute signature over DER SET OF (0x31), then encode as [0] IMPLICIT (0xa0).
  const signedAttrsSet = derSet(...attrs);
  const signedAttrsImplicit = concat(new Uint8Array([0xa0]), signedAttrsSet.subarray(1));
  const signature = await signBytes(identity, signedAttrsSet);

  const issuerAndSerial = derSeq(identity.cert.issuerRaw, identity.cert.serialRaw);
  const digestAlgId = derAlgId(digestOid, true);

  const signerInfo = derSeq(
    derInt(1),
    issuerAndSerial,
    digestAlgId,
    signedAttrsImplicit,
    sigAlg,
    derOctetString(signature)
  );

  const encapContentInfo = encapContent
    ? derSeq(derOid(contentTypeOid), derExplicit(0, encapContent))
    : derSeq(derOid(contentTypeOid));

  const allCerts = [identity.cert.der, ...identity.chain];
  const certsImplicit = derImplicit(0, true, ...allCerts);

  const signedData = derSeq(
    derInt(1),
    derSet(digestAlgId),
    encapContentInfo,
    certsImplicit,
    derSet(signerInfo)
  );

  return derSeq(derOid(OID_PKCS7_SIGNED_DATA), derExplicit(0, signedData));
}

// --- Mach-O 64-bit CMS Code Signing ---
const MH_MAGIC_64 = 0xfeedfacf;
const MH_EXECUTE = 2;
const LC_SEGMENT_64 = 0x19;
const LC_CODE_SIGNATURE = 0x1d;
const CSMAGIC_EMBEDDED_SIGNATURE = 0xfade0cc0;
const CSMAGIC_CODEDIRECTORY = 0xfade0c02;
const CSMAGIC_REQUIREMENTS = 0xfade0c01;
const CSMAGIC_BLOBWRAPPER = 0xfade0b01;
const CSSLOT_CODEDIRECTORY = 0;
const CSSLOT_REQUIREMENTS = 2;
const CSSLOT_SIGNATURESLOT = 0x10000;
const CS_VERSION_EXECSEG = 0x20400;
const CS_HASHTYPE_SHA256 = 2;
const CS_EXECSEG_MAIN_BINARY = 1;
const MACHO_PAGE_SIZE = 4096;
const MACHO_SEGMENT_ALIGN = 16384; // Apple Silicon 16 KiB vm page

function readCString(bytes, start, maxLen) {
  let end = start;
  const limit = Math.min(bytes.length, start + maxLen);
  while (end < limit && bytes[end] !== 0) end++;
  return decoder.decode(bytes.subarray(start, end));
}

function buildAppleCdHashesPlist(cdHash20) {
  const b64 = toBase64(cdHash20);
  return encoder.encode(
    `<?xml version="1.0" encoding="UTF-8"?>\n` +
      `<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">\n` +
      `<plist version="1.0">\n<dict>\n\t<key>cdhashes</key>\n\t<array>\n\t\t<data>\n\t\t${b64}\n\t\t</data>\n\t</array>\n</dict>\n</plist>\n`
  );
}

async function buildMachoCodeDirectory(prefix, ident, execSegBase, execSegLimit, isMain, reqHash) {
  const identBytes = encoder.encode(ident);
  const nCodeSlots = Math.ceil(prefix.length / MACHO_PAGE_SIZE);
  const nSpecialSlots = 2; // slot -1 (Info.plist = zeros), slot -2 (Requirements)
  const headerSize = 88; // v0x20400 CodeDirectory header
  const identOffset = headerSize;
  const specialHashesStart = Math.ceil((identOffset + identBytes.length + 1) / 16) * 16;
  const hashOffset = specialHashesStart + nSpecialSlots * 32;
  const totalLen = hashOffset + nCodeSlots * 32;

  const cd = new Uint8Array(totalLen);
  const dv = new DataView(cd.buffer);
  dv.setUint32(0, CSMAGIC_CODEDIRECTORY, false);
  dv.setUint32(4, totalLen, false);
  dv.setUint32(8, CS_VERSION_EXECSEG, false);
  dv.setUint32(12, 0, false); // flags = 0 (real cryptographic signature, not CS_ADHOC)
  dv.setUint32(16, hashOffset, false);
  dv.setUint32(20, identOffset, false);
  dv.setUint32(24, nSpecialSlots, false);
  dv.setUint32(28, nCodeSlots, false);
  dv.setUint32(32, prefix.length >>> 0, false);
  cd[36] = 32; // hashSize
  cd[37] = CS_HASHTYPE_SHA256;
  cd[38] = 0; // platform
  cd[39] = 12; // pageSize log2 (4096)
  // 40..55: spare2, scatterOffset, teamOffset, spare3 = 0
  dv.setBigUint64(56, 0n, false); // codeLimit64
  dv.setBigUint64(64, BigInt(execSegBase), false);
  dv.setBigUint64(72, BigInt(execSegLimit), false);
  dv.setBigUint64(80, BigInt(isMain ? CS_EXECSEG_MAIN_BINARY : 0), false);

  cd.set(identBytes, identOffset);

  // Special slot -2 (Requirements) is at hashOffset - 2 * 32; slot -1 (Info.plist) stays all zeros.
  cd.set(reqHash, hashOffset - 2 * 32);

  for (let p = 0; p < nCodeSlots; p++) {
    const start = p * MACHO_PAGE_SIZE;
    const end = Math.min(start + MACHO_PAGE_SIZE, prefix.length);
    const h = await sha256(prefix.subarray(start, end));
    cd.set(h, hashOffset + p * 32);
  }
  return cd;
}

function buildMachoSuperBlob(codeDir, reqBlob, cmsDer, targetTotalSize = 0) {
  const blobWrapper = new Uint8Array(8 + cmsDer.length);
  const wv = new DataView(blobWrapper.buffer);
  wv.setUint32(0, CSMAGIC_BLOBWRAPPER, false);
  wv.setUint32(4, blobWrapper.length, false);
  blobWrapper.set(cmsDer, 8);

  const indexCount = 3;
  const headerLen = 12 + indexCount * 8;
  const cdOff = headerLen;
  const reqOff = cdOff + codeDir.length;
  const cmsOff = reqOff + reqBlob.length;
  const minTotal = cmsOff + blobWrapper.length;
  const total = Math.max(minTotal, targetTotalSize);

  const out = new Uint8Array(total);
  const dv = new DataView(out.buffer);
  dv.setUint32(0, CSMAGIC_EMBEDDED_SIGNATURE, false);
  dv.setUint32(4, total, false);
  dv.setUint32(8, indexCount, false);

  dv.setUint32(12, CSSLOT_CODEDIRECTORY, false);
  dv.setUint32(16, cdOff, false);
  dv.setUint32(20, CSSLOT_REQUIREMENTS, false);
  dv.setUint32(24, reqOff, false);
  dv.setUint32(28, CSSLOT_SIGNATURESLOT, false);
  dv.setUint32(32, cmsOff, false);

  out.set(codeDir, cdOff);
  out.set(reqBlob, reqOff);
  out.set(blobWrapper, cmsOff);
  return out;
}

export async function signMachO(imageBytes, identity, identName = "playground") {
  if (imageBytes.length < 32) throw new Error("Mach-O image too small");
  const dv0 = new DataView(imageBytes.buffer, imageBytes.byteOffset, imageBytes.byteLength);
  if (dv0.getUint32(0, true) !== MH_MAGIC_64) {
    throw new Error("not a 64-bit little-endian Mach-O binary");
  }
  const filetype = dv0.getUint32(12, true);
  const ncmds = dv0.getUint32(16, true);
  const isMain = filetype === MH_EXECUTE;

  let textFileOff = 0;
  let textFileSize = 0;
  let linkeditCmdOff = -1;
  let linkeditFileOff = 0;
  let codeSigCmdOff = -1;
  let codeSigDataOff = 0;

  let off = 32;
  for (let i = 0; i < ncmds; i++) {
    if (off + 8 > imageBytes.length) throw new Error("truncated Mach-O load commands");
    const cmd = dv0.getUint32(off, true);
    const cmdsize = dv0.getUint32(off + 4, true);
    if (cmdsize < 8 || off + cmdsize > imageBytes.length) {
      throw new Error("malformed Mach-O load command size");
    }
    if (cmd === LC_SEGMENT_64) {
      if (cmdsize < 72) throw new Error("truncated LC_SEGMENT_64 command");
      const segName = readCString(imageBytes, off + 8, 16);
      if (segName === "__TEXT") {
        textFileOff = Number(dv0.getBigUint64(off + 40, true));
        textFileSize = Number(dv0.getBigUint64(off + 48, true));
      } else if (segName === "__LINKEDIT") {
        linkeditCmdOff = off;
        linkeditFileOff = Number(dv0.getBigUint64(off + 40, true));
      }
    } else if (cmd === LC_CODE_SIGNATURE) {
      if (cmdsize < 16) throw new Error("truncated LC_CODE_SIGNATURE command");
      codeSigCmdOff = off;
      codeSigDataOff = dv0.getUint32(off + 8, true);
    }
    off += cmdsize;
  }

  if (
    linkeditCmdOff < 0 ||
    codeSigCmdOff < 0 ||
    codeSigDataOff === 0 ||
    codeSigDataOff > imageBytes.length ||
    codeSigDataOff < linkeditFileOff
  ) {
    throw new Error("Mach-O image is missing valid __LINKEDIT or LC_CODE_SIGNATURE");
  }

  // Copy prefix up to existing LC_CODE_SIGNATURE offset.
  const prefix = imageBytes.slice(0, codeSigDataOff);
  const pdv = new DataView(prefix.buffer);

  // Empty Requirements SuperBlob (standard codesign slot 2).
  const reqBlob = new Uint8Array(12);
  const rdv = new DataView(reqBlob.buffer);
  rdv.setUint32(0, CSMAGIC_REQUIREMENTS, false);
  rdv.setUint32(4, 12, false);
  rdv.setUint32(8, 0, false);
  const reqHash = await sha256(reqBlob);

  const useSha384 = identity.keyType === "ecdsa" && identity.namedCurve === "P-384";
  const signingTime = new Date();

  async function buildCmsForCd(codeDir) {
    const cdHash32 = await sha256(codeDir);
    const cdDigestForCms = useSha384 ? await sha384(codeDir) : cdHash32;
    const plistBytes = buildAppleCdHashesPlist(cdHash32.subarray(0, 20));
    const cdHashes2Val = derSeq(derOid(OID_SHA256), derOctetString(cdHash32));
    return buildCmsSignedData({
      identity,
      contentTypeOid: OID_PKCS7_DATA,
      encapContent: null,
      digestBytes: cdDigestForCms,
      signingTime,
      useSha384,
      extraAttrs: [
        derSeq(derOid(OID_APPLE_CDHASHES), derSet(derOctetString(plistBytes))),
        derSeq(derOid(OID_APPLE_CDHASHES2), derSet(cdHashes2Val)),
      ],
    });
  }

  // Pass 1: measure exact SuperBlob size (add 16-byte safety margin for variable-length ECDSA DER sigs,
  // rounded up to 16-byte alignment so datasize stays fixed across pass 2).
  const probeCd = await buildMachoCodeDirectory(prefix, identName, textFileOff, textFileSize, isMain, reqHash);
  const probeCms = await buildCmsForCd(probeCd);
  const minSigSize = 12 + 3 * 8 + probeCd.length + reqBlob.length + 8 + probeCms.length;
  const reservedSigSize = Math.ceil((minSigSize + 16) / 16) * 16;

  // Patch LC_CODE_SIGNATURE.datasize and __LINKEDIT.filesize/vmsize BEFORE final hashing!
  const newLinkeditFileSize = (codeSigDataOff - linkeditFileOff) + reservedSigSize;
  const newLinkeditVmSize =
    Math.ceil(newLinkeditFileSize / MACHO_SEGMENT_ALIGN) * MACHO_SEGMENT_ALIGN;
  pdv.setUint32(codeSigCmdOff + 12, reservedSigSize, true);
  pdv.setBigUint64(linkeditCmdOff + 32, BigInt(newLinkeditVmSize), true); // vmsize
  pdv.setBigUint64(linkeditCmdOff + 48, BigInt(newLinkeditFileSize), true); // filesize

  // Pass 2: compute final CodeDirectory over patched prefix and sign it.
  const finalCd = await buildMachoCodeDirectory(prefix, identName, textFileOff, textFileSize, isMain, reqHash);
  const finalCms = await buildCmsForCd(finalCd);
  const superBlob = buildMachoSuperBlob(finalCd, reqBlob, finalCms, reservedSigSize);
  if (superBlob.length !== reservedSigSize) {
    throw new Error("Mach-O CMS signature exceeded reserved size");
  }

  return concat(prefix, superBlob);
}

// --- Windows PE32+ Authenticode Signing ---
function computePeChecksum(image, checkSumOff) {
  let sum = 0;
  for (let i = 0; i < image.length; i += 2) {
    if (i >= checkSumOff && i < checkSumOff + 4) continue;
    const lo = image[i];
    const hi = i + 1 < image.length ? image[i + 1] : 0;
    sum += lo | (hi << 8);
    sum = (sum & 0xffff) + (sum >>> 16);
  }
  return (((sum & 0xffff) + image.length) >>> 0);
}

async function computePeAuthenticodeDigest(peBytes, checkSumOff, certDirOff, sizeOfHeaders, sections) {
  const chunks = [];
  chunks.push(peBytes.subarray(0, checkSumOff));
  chunks.push(peBytes.subarray(checkSumOff + 4, certDirOff));
  chunks.push(peBytes.subarray(certDirOff + 8, sizeOfHeaders));

  const sorted = [...sections]
    .filter((s) => s.rawSize > 0)
    .sort((a, b) => a.rawPtr - b.rawPtr);

  let sumOfBytesHashed = sizeOfHeaders;
  for (const s of sorted) {
    const end = Math.min(s.rawPtr + s.rawSize, peBytes.length);
    if (s.rawPtr < peBytes.length && end > s.rawPtr) {
      chunks.push(peBytes.subarray(s.rawPtr, end));
      sumOfBytesHashed = Math.max(sumOfBytesHashed, end);
    }
  }
  if (sumOfBytesHashed < peBytes.length) {
    chunks.push(peBytes.subarray(sumOfBytesHashed));
  }
  return sha256(concat(...chunks));
}

export async function signPE(imageBytes, identity) {
  if (imageBytes.length < 0x40 || imageBytes[0] !== 0x4d || imageBytes[1] !== 0x5a) {
    throw new Error("not a PE executable (missing MZ header)");
  }
  const dv0 = new DataView(imageBytes.buffer, imageBytes.byteOffset, imageBytes.byteLength);
  const peOff = dv0.getUint32(0x3c, true);
  if (peOff + 24 + 240 > imageBytes.length || dv0.getUint32(peOff, true) !== 0x00004550) {
    throw new Error("invalid PE header");
  }

  const numSections = dv0.getUint16(peOff + 6, true);
  const optHeaderSize = dv0.getUint16(peOff + 20, true);
  const optOff = peOff + 24;
  if (optHeaderSize < 152 || optOff + optHeaderSize > imageBytes.length) {
    throw new Error("PE32+ optional header is truncated or missing Security DataDirectory");
  }
  if (dv0.getUint16(optOff, true) !== 0x20b) {
    throw new Error("only PE32+ (64-bit) images are supported");
  }
  const numRvaAndSizes = dv0.getUint32(optOff + 108, true);
  if (numRvaAndSizes < 5) {
    throw new Error("PE32+ image lacks Security DataDirectory entry");
  }

  const sizeOfHeaders = dv0.getUint32(optOff + 60, true);
  const checkSumOff = optOff + 64;
  const certDirOff = optOff + 112 + 4 * 8; // DataDirectory[4] = IMAGE_DIRECTORY_ENTRY_SECURITY
  const existingCertOff = dv0.getUint32(certDirOff, true);
  const existingCertSize = dv0.getUint32(certDirOff + 4, true);

  // Strip any existing trailing certificate table before re-signing.
  let baseLen = imageBytes.length;
  if (
    existingCertOff >= sizeOfHeaders &&
    existingCertOff <= imageBytes.length &&
    existingCertOff + existingCertSize === imageBytes.length
  ) {
    baseLen = existingCertOff;
  }

  // Pad PE body to 8-byte alignment as required by Authenticode.
  const paddedBaseLen = Math.ceil(baseLen / 8) * 8;
  const peBase = new Uint8Array(paddedBaseLen);
  peBase.set(imageBytes.subarray(0, baseLen), 0);

  // Parse section table.
  const sections = [];
  const secTableOff = optOff + optHeaderSize;
  if (sizeOfHeaders > peBase.length || secTableOff + numSections * 40 > peBase.length) {
    throw new Error("truncated PE headers or section table");
  }
  const pdv = new DataView(peBase.buffer);
  for (let i = 0; i < numSections; i++) {
    const sOff = secTableOff + i * 40;
    const rawSize = pdv.getUint32(sOff + 16, true);
    const rawPtr = pdv.getUint32(sOff + 20, true);
    sections.push({ rawPtr, rawSize });
  }

  const useSha384 = identity.keyType === "ecdsa" && identity.namedCurve === "P-384";
  const peDigest = await computePeAuthenticodeDigest(
    peBase,
    checkSumOff,
    certDirOff,
    sizeOfHeaders,
    sections
  );

  // SpcPeImageData { flags BIT STRING (0), file [0] EXPLICIT { [2] EXPLICIT { [0] IMPLICIT "<<<Obsolete>>>" (UTF-16BE) } } }
  const obsoleteUtf16Be = new Uint8Array([
    0x00, 0x3c, 0x00, 0x3c, 0x00, 0x3c, 0x00, 0x4f, 0x00, 0x62, 0x00, 0x73,
    0x00, 0x6f, 0x00, 0x6c, 0x00, 0x65, 0x00, 0x74, 0x00, 0x65, 0x00, 0x3e,
    0x00, 0x3e, 0x00, 0x3e,
  ]);
  const spcPeImageData = derSeq(
    derBitString(new Uint8Array([]), 0),
    derExplicit(0, derExplicit(2, derImplicit(0, false, obsoleteUtf16Be)))
  );

  // SpcIndirectDataContent
  const spcIndirectData = derSeq(
    derSeq(derOid(OID_SPC_PE_IMAGE_DATA), spcPeImageData),
    derSeq(derAlgId(OID_SHA256, true), derOctetString(peDigest))
  );

  // Per Microsoft Authenticode / RFC 2315, messageDigest hashes the *content octets*
  // (excluding the outer SEQUENCE tag+length) of SpcIndirectDataContent.
  const spcTlv = readTlv(spcIndirectData, 0);
  const contentDigest = useSha384
    ? await sha384(spcTlv.value)
    : await sha256(spcTlv.value);

  const cmsDer = await buildCmsSignedData({
    identity,
    contentTypeOid: OID_SPC_INDIRECT_DATA,
    encapContent: spcIndirectData,
    digestBytes: contentDigest,
    useSha384,
    extraAttrs: [derSeq(derOid(OID_SPC_SP_OPUS_INFO), derSet(derSeq()))],
  });

  // WIN_CERTIFICATE (8-byte header + PKCS#7 DER; DataDirectory.Size is 8-byte aligned).
  const winCertLen = Math.ceil((8 + cmsDer.length) / 8) * 8;
  const winCert = new Uint8Array(winCertLen);
  const wdv = new DataView(winCert.buffer);
  wdv.setUint32(0, 8 + cmsDer.length, true); // dwLength (exact unpadded WIN_CERTIFICATE length)
  wdv.setUint16(4, 0x0200, true); // wRevision = WIN_CERT_REVISION_2_0
  wdv.setUint16(6, 0x0002, true); // wCertificateType = WIN_CERT_TYPE_PKCS_SIGNED_DATA
  winCert.set(cmsDer, 8);

  const signed = concat(peBase, winCert);
  const sdv = new DataView(signed.buffer);
  sdv.setUint32(certDirOff, paddedBaseLen, true);
  sdv.setUint32(certDirOff + 4, winCertLen, true);
  sdv.setUint32(checkSumOff, computePeChecksum(signed, checkSumOff), true);
  return signed;
}

export async function signBinary(imageBytes, target, binaryKind, identity, filename) {
  const kind = signingKindFor(target, binaryKind);
  if (!kind) {
    throw new Error(`signing is not supported for ${target} (${binaryKind})`);
  }
  if (kind === "macho") {
    const bytes = await signMachO(imageBytes, identity, filename || "playground");
    return {
      bytes,
      summary: `Mach-O CMS (${identity.cn}, ${identity.keyLabel})`,
    };
  }
  const bytes = await signPE(imageBytes, identity);
  return {
    bytes,
    summary: `PE Authenticode SHA-256 (${identity.cn}, ${identity.keyLabel})`,
  };
}
