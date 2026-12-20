export type RemoteTarget = { id: string; endpoint: string };

export function remoteTarget(provider: RemoteTarget) {
  return { id: provider.id.trim(), endpoint: provider.endpoint.trim().replace(/\/+$/, "") };
}

export function hasRemoteConsent(
  consents: readonly { projectId: string; provider: string; endpoint: string }[],
  projectId: string | undefined,
  provider: RemoteTarget,
) {
  const expected = remoteTarget(provider);
  return consents.some(
    (consent) =>
      consent.projectId === projectId && consent.provider === expected.id && consent.endpoint === expected.endpoint,
  );
}

export function providerError(error: string) {
  switch (error) {
    case "AuthenticationFailed":
      return "Authentication failed. Check the key and provider permissions.";
    case "RateLimited":
      return "Provider rate limit reached. Try again later.";
    default:
      return error;
  }
}
