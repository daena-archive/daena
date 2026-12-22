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
  // The plugin broker can prefix a provider error with the failed RPC.
  if (/\bRemoteContextDenied\b/.test(error))
    return "Remote access is not allowed for this project. Go to Project → AI → Allow remote provider, then retry.";
  switch (error) {
    case "OutputValidationFailed":
      return "The provider returned suggestions in an unsupported format. Check the model’s structured output settings and retry.";
    case "InvalidProviderResponse":
      return "The provider returned an invalid response. Check the model and retry.";
    case "AuthenticationFailed":
      return "Authentication failed. Check the key and provider permissions.";
    case "RateLimited":
      return "Provider rate limit reached. Try again later.";
    default:
      return error;
  }
}
