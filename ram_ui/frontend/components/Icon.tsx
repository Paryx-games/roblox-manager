type IconProps = {
  name: string;
  tone?: "image" | "current-color";
};

function getCurrentColorIconContent(name: string) {
  switch (name) {
    case "remove-group":
      return <><path d="M2 21a8 8 0 0 1 13.292-6"/><circle cx="10" cy="8" r="5"/><path d="M22 19h-6"/></>;
    case "ban":
      return <><path d="M4.929 4.929 19.07 19.071" /><circle cx="12" cy="12" r="10" /></>;
    case "lock":
      return <><rect width="18" height="11" x="3" y="11" rx="2" ry="2"/><path d="M7 11V7a5 5 0 0 1 10 0v4"/></>;
    case "info-mark":
      return <><path d="M12 11v7" /><path d="M12 6h.01" /></>;
    case "exclamation":
      return <><path d="M9.8 6a2.2 2.2 0 0 1 4.4 0l-.65 7.6a1.55 1.55 0 0 1-3.1 0Z" fill="currentColor" stroke="none" /><circle cx="12" cy="18.2" r="1.65" fill="currentColor" stroke="none" /></>;
    case "list":
      return (
        <>
          <path d="M3 5h.01" />
          <path d="M3 12h.01" />
          <path d="M3 19h.01" />
          <path d="M8 5h13" />
          <path d="M8 12h13" />
          <path d="M8 19h13" />
        </>
      );
    case "delete":
      return (
        <>
          <path d="M10 11v6" />
          <path d="M14 11v6" />
          <path d="M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6" />
          <path d="M3 6h18" />
          <path d="M8 6V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2" />
        </>
      );
    case "kill":
      return (
        <>
          <path d="m12.5 17-.5-1-.5 1h1z" />
          <path d="M15 22a1 1 0 0 0 1-1v-1a2 2 0 0 0 1.56-3.25 8 8 0 1 0-11.12 0A2 2 0 0 0 8 20v1a1 1 0 0 0 1 1z" />
          <circle cx="15" cy="12" r="1" />
          <circle cx="9" cy="12" r="1" />
        </>
      );
    case "octagon-alert":
      return (
        <>
          <path d="M12 16h.01" />
          <path d="M12 8v4" />
          <path d="m7.86 2-5.86 5.86v8.28L7.86 22h8.28L22 16.14V7.86L16.14 2z" />
        </>
      );
    case "triangle-alert":
    case "warning":
      return (
        <>
          <path d="m21.73 18-8-14a2 2 0 0 0-3.48 0l-8 14A2 2 0 0 0 4 21h16a2 2 0 0 0 1.73-3" />
          <path d="M12 9v4" />
          <path d="M12 17h.01" />
        </>
      );
    case "check":
      return <path d="m5 12 4 4L19 6" />;
    case "close":
      return (
        <>
          <path d="M18 6 6 18" />
          <path d="m6 6 12 12" />
        </>
      );
    case "globe":
      return (
        <>
          <circle cx="12" cy="12" r="10" />
          <path d="M2 12h20" />
          <path d="M12 2a15.3 15.3 0 0 1 0 20" />
          <path d="M12 2a15.3 15.3 0 0 0 0 20" />
        </>
      );
    case "globe-off":
      return (
        <>
          <path d="M10.7 5.1a10 10 0 0 1 8.2 13.2" />
          <path d="M5.1 5.1a10 10 0 0 0 13.8 13.8" />
          <path d="M2 12h5" />
          <path d="M17 12h5" />
          <path d="M12 2v5" />
          <path d="M12 17v5" />
          <path d="m3 3 18 18" />
        </>
      );
    case "shield-check":
      return <><path d="M20 13c0 5-3.5 7.5-8 8.5C7.5 20.5 4 18 4 13V6l8-3 8 3v7Z" /><path d="m9 12 2 2 4-4" /></>;
    case "shield-x":
      return <><path d="M20 13c0 5-3.5 7.5-8 8.5C7.5 20.5 4 18 4 13V6l8-3 8 3v7Z" /><path d="m10 10 4 4m0-4-4 4" /></>;
    case "shield-question-mark":
      return (
        <>
          <path d="M20 13c0 5-3.5 7.5-8 8.5C7.5 20.5 4 18 4 13V6l8-3 8 3v7Z" />
          <path d="M9.1 9a3 3 0 1 1 5.8 1c0 2-3 2-3 4" />
          <path d="M12 17h.01" />
        </>
      );
    case "refresh":
      return (
        <>
          <path d="M3 12a9 9 0 0 1 9-9 9.75 9.75 0 0 1 6.74 2.74L21 8" />
          <path d="M21 3v5h-5" />
          <path d="M21 12a9 9 0 0 1-9 9 9.75 9.75 0 0 1-6.74-2.74L3 16" />
          <path d="M8 16H3v5" />
        </>
      );
    default:
      return null;
  }
}

export function Icon({ name, tone = "image" }: IconProps) {
  if (tone === "current-color") {
    const content = getCurrentColorIconContent(name);
    if (content) {
      return (
        <svg
          className="account-icon account-icon-current-color"
          data-icon-name={name}
          viewBox="0 0 24 24"
          fill="none"
          stroke="currentColor"
          strokeWidth="2"
          strokeLinecap="round"
          strokeLinejoin="round"
          aria-hidden="true"
        >
          {content}
        </svg>
      );
    }
  }

  return (
    <img
      className="account-icon"
      src={`/icons/${name}.${name === "roblox" || name === "roblox-studio" ? "png" : "svg"}`}
      alt=""
      aria-hidden="true"
    />
  );
}
