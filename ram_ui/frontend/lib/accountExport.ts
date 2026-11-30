import type { AccountExportOptions } from "./ipc";

function hasShortPasswordComplexity(password: string) {
  const characters = Array.from(password);
  const hasUppercase = characters.some((character) => character >= "A" && character <= "Z");
  const hasNumber = characters.some((character) => character >= "0" && character <= "9");
  const hasSpecial = characters.some((character) => {
    const code = character.codePointAt(0) ?? 0;
    return (code >= 33 && code <= 47) || (code >= 58 && code <= 64) ||
      (code >= 91 && code <= 96) || (code >= 123 && code <= 126);
  });
  return hasUppercase && hasNumber && hasSpecial;
}

export function exportValidation(options: AccountExportOptions, confirmPassword: string): string | null {
  if (!options.accountIds.length || options.accountIds.length > 500) return "Select between 1 and 500 accounts.";
  if (!options.fields.length) return "Select at least one field.";
  if (options.fields.includes("cookie") && options.encryption === "none") return "Cookies require a recommended encryption method.";
  if (options.encryption !== "none") {
    if (([...options.password].length < 8 && !hasShortPasswordComplexity(options.password)) || new TextEncoder().encode(options.password).length > 1024 || !options.password.trim()) return "Use at least 8 characters, or a shorter password with an uppercase letter, a number, and a special character. Passwords can be at most 1024 bytes.";
    if (options.password !== confirmPassword) return "The export passwords do not match.";
  } else if (options.password) {
    return "Choose an encryption method to use an export password.";
  }
  return null;
}
