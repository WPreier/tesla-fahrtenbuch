// Passkeys (WebAuthn Level 3): Umwandlung zwischen Browser und fb-api.

export const b64 = (puffer) =>
  btoa(String.fromCharCode(...new Uint8Array(puffer)))
    .replaceAll("+", "-").replaceAll("/", "_").replaceAll("=", "");

const bytes = (text) =>
  Uint8Array.from(atob(text.replaceAll("-", "+").replaceAll("_", "/")), (z) => z.charCodeAt(0));

/** Legt einen Passkey an. `a` ist die Antwort von `…/beginnen`. */
export async function anlegen(a) {
  const k = await navigator.credentials.create({
    publicKey: {
      challenge: bytes(a.aufgabe),
      rp: { id: a.rp, name: "PPC Fahrtenbuch" },
      user: { id: bytes(a.person), name: a.name, displayName: a.name },
      pubKeyCredParams: [-8, -7, -257].map((alg) => ({ type: "public-key", alg })),
      authenticatorSelection: { residentKey: "required", userVerification: "required" },
      excludeCredentials: a.vorhanden.map((id) => ({ type: "public-key", id: bytes(id) })),
      attestation: "none",
    },
  });
  return {
    client_data: b64(k.response.clientDataJSON),
    attestation: b64(k.response.attestationObject),
  };
}

/** Lässt die Person ihren Passkey verwenden. */
export async function nachweisen(a) {
  const k = await navigator.credentials.get({
    publicKey: { challenge: bytes(a.aufgabe), rpId: a.rp, userVerification: "required" },
  });
  return {
    kennung: b64(k.rawId),
    client_data: b64(k.response.clientDataJSON),
    auth_data: b64(k.response.authenticatorData),
    signatur: b64(k.response.signature),
  };
}
