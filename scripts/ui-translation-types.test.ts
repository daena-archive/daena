import { en } from "../src/lib/i18n/en";
import { ja } from "../src/lib/i18n/ja";

// Check shared formatter signatures only in the translation task. New and obsolete fields may coexist.
type SharedMessages = {
  [S in keyof typeof en & keyof typeof ja]: Pick<(typeof en)[S], keyof (typeof en)[S] & keyof (typeof ja)[S]>;
};
ja satisfies SharedMessages;
