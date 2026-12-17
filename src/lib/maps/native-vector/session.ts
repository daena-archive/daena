export type NativeVectorSessionApi = {
  save: () => Promise<void>;
  isDirty: () => boolean;
  teardown: () => void;
};

/** Each location owns a slot. A late unmount can only release its own registration. */
export class NativeVectorSession {
  current: NativeVectorSessionApi | null = null;

  registerNativeVectorSession(api: NativeVectorSessionApi) {
    this.current = api;
    return () => {
      if (this.current === api) this.current = null;
    };
  }
}
