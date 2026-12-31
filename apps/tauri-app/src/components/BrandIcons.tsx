import React from "react";

interface IconProps {
  className?: string;
  size?: number;
}

export const AppCubeLogo: React.FC<IconProps> = ({ className, size }) => (
  <svg
    viewBox="0 0 64 64"
    fill="none"
    width={size}
    height={size}
    className={className ?? (size ? "shrink-0" : "w-12 h-12 shrink-0")}
  >
    <path
      d="M32 6L55 19.2V45.6L32 58.8L9 45.6V19.2L32 6Z"
      fill="url(#cube_grad)"
    />
    <path d="M32 6L55 19.2L32 32.4L9 19.2L32 6Z" fill="#4D9BFF" />
    <path d="M32 32.4L55 19.2V45.6L32 58.8V32.4Z" fill="#1A73F8" />
    <path d="M32 32.4L9 19.2V45.6L32 58.8V32.4Z" fill="#2B82FF" />
    <path
      d="M32 32.4L55 19.2M32 32.4L9 19.2M32 32.4V58.8"
      stroke="white"
      strokeWidth="2.4"
      strokeLinecap="round"
      strokeLinejoin="round"
    />
    <defs>
      <linearGradient
        id="cube_grad"
        x1="9"
        y1="6"
        x2="55"
        y2="58.8"
        gradientUnits="userSpaceOnUse"
      >
        <stop stopColor="#4A9BFF" />
        <stop offset="1" stopColor="#1668E8" />
      </linearGradient>
    </defs>
  </svg>
);

export const LanguageIcon: React.FC<{ id: string; size?: "sm" | "md" | "lg" }> = ({
  id,
  size = "sm",
}) => {
  const dim =
    size === "lg"
      ? "w-16 h-16 shrink-0"
      : size === "md"
      ? "w-11 h-11 shrink-0"
      : "w-10 h-10 shrink-0";

  switch (id) {
    case "nodejs":
      return (
        <svg viewBox="0 0 64 64" fill="none" className={dim}>
          <path
            d="M32 5L55 18.2V44.8L32 58L9 44.8V18.2L32 5Z"
            fill={size === "lg" ? "#FFFFFF" : "#5FA04E"}
            stroke="#5FA04E"
            strokeWidth={size === "lg" ? "5" : "0"}
            strokeLinejoin="round"
          />
          <text
            x="32"
            y="40"
            textAnchor="middle"
            fill={size === "lg" ? "#5FA04E" : "#FFFFFF"}
            fontSize={size === "lg" ? "24" : "22"}
            fontWeight="800"
            fontFamily="Segoe UI, sans-serif"
          >
            JS
          </text>
        </svg>
      );
    case "python":
      return (
        <svg viewBox="0 0 64 64" fill="none" className={dim}>
          <path
            d="M31.6 10C21.5 10 22.1 14.4 22.1 14.4V19.6H32V21.2H18.1C18.1 21.2 11.5 20.5 11.5 30.8C11.5 41.1 17.3 40.7 17.3 40.7H20.8V35.8C20.8 35.8 20.6 30 26.5 30H36.2C36.2 30 41.7 30.1 41.7 24.7V15.5C41.7 15.5 42.5 10 31.6 10ZM26.2 13.4C27.4 13.4 28.4 14.4 28.4 15.6C28.4 16.8 27.4 17.8 26.2 17.8C25 17.8 24 16.8 24 15.6C24 14.4 25 13.4 26.2 13.4Z"
            fill="#3776AB"
            fillRule="evenodd"
            clipRule="evenodd"
          />
          <path
            d="M32.4 54C42.5 54 41.9 49.6 41.9 49.6V44.4H32V42.8H45.9C45.9 42.8 52.5 43.5 52.5 33.2C52.5 22.9 46.7 23.3 46.7 23.3H43.2V28.2C43.2 28.2 43.4 34 37.5 34H27.8C27.8 34 22.3 33.9 22.3 39.3V48.5C22.3 48.5 21.5 54 32.4 54ZM37.8 50.6C36.6 50.6 35.6 49.6 35.6 48.4C35.6 47.2 36.6 46.2 37.8 46.2C39 46.2 40 47.2 40 48.4C40 49.6 39 50.6 37.8 50.6Z"
            fill="#FFD43B"
            fillRule="evenodd"
            clipRule="evenodd"
          />
        </svg>
      );
    case "go":
      return (
        <svg viewBox="0 0 64 64" fill="none" className={dim}>
          <rect x="6" y="25" width="9" height="2.6" rx="1.3" fill="#00ACD7" />
          <rect x="3" y="30.5" width="11" height="2.6" rx="1.3" fill="#00ACD7" />
          <rect x="8" y="36" width="7" height="2.6" rx="1.3" fill="#00ACD7" />
          <text
            x="38"
            y="41"
            textAnchor="middle"
            fill="#00ACD7"
            fontSize="24"
            fontWeight="900"
            fontStyle="italic"
            fontFamily="Segoe UI, sans-serif"
          >
            GO
          </text>
        </svg>
      );
    case "rust":
      return (
        <svg viewBox="0 0 64 64" fill="none" className={dim}>
          <circle cx="32" cy="32" r="24" fill="#1F2328" />
          <circle
            cx="32"
            cy="32"
            r="18"
            stroke="#F74C00"
            strokeWidth="3.5"
            strokeDasharray="6 3.5"
          />
          <text
            x="32"
            y="40"
            textAnchor="middle"
            fill="#FFFFFF"
            fontSize="24"
            fontWeight="900"
            fontFamily="Georgia, serif"
          >
            R
          </text>
        </svg>
      );
    case "flutter":
      return (
        <svg viewBox="0 0 64 64" fill="none" className={dim}>
          <path d="M36 8L12 32L19.5 39.5L51 8H36Z" fill="#54C5F8" />
          <path d="M36 30.5L23.5 43L31 50.5L51 30.5H36Z" fill="#54C5F8" />
          <path d="M31 50.5L36 55.5H51L38.5 43L31 50.5Z" fill="#01579B" />
          <path d="M23.5 43L31 35.5L38.5 43L31 50.5L23.5 43Z" fill="#29B6F6" />
        </svg>
      );
    case "dotnet":
      return (
        <svg viewBox="0 0 64 64" fill="none" className={dim}>
          <rect x="6" y="6" width="52" height="52" rx="12" fill="#512BD4" />
          <text
            x="32"
            y="39"
            textAnchor="middle"
            fill="#FFFFFF"
            fontSize="18"
            fontWeight="800"
            fontFamily="Segoe UI, sans-serif"
          >
            .NET
          </text>
        </svg>
      );
    case "git":
      return (
        <svg viewBox="0 0 64 64" fill="none" className={dim}>
          <rect
            x="32"
            y="6"
            width="36.8"
            height="36.8"
            rx="6"
            transform="rotate(45 32 6)"
            fill="#F05032"
          />
          <path
            d="M25 20L32 27M32 27V42M32 27L40 35"
            stroke="#FFFFFF"
            strokeWidth="3.5"
            strokeLinecap="round"
          />
          <circle cx="32" cy="27" r="3.6" fill="#FFFFFF" />
          <circle cx="32" cy="42" r="3.6" fill="#FFFFFF" />
          <circle cx="40" cy="35" r="3.6" fill="#FFFFFF" />
        </svg>
      );
    case "php":
      return (
        <svg viewBox="0 0 64 64" fill="none" className={dim}>
          <ellipse cx="32" cy="32" rx="26" ry="16" fill="#777BB4" />
          <ellipse
            cx="32"
            cy="32"
            rx="23.5"
            ry="13.5"
            stroke="#FFFFFF"
            strokeWidth="1.8"
            strokeOpacity="0.65"
          />
          <text
            x="32"
            y="38"
            textAnchor="middle"
            fill="#FFFFFF"
            fontSize="17"
            fontWeight="800"
            fontStyle="italic"
            fontFamily="Segoe UI, sans-serif"
          >
            php
          </text>
        </svg>
      );
    case "java":
      return (
        <svg viewBox="0 0 64 64" fill="none" className={dim}>
          <path
            d="M34 11C31 15 39 18 35 23C32 27 38 29 36 33"
            stroke="#E76F00"
            strokeWidth="2.8"
            strokeLinecap="round"
          />
          <path
            d="M27 16C25 19 31 22 28 26"
            stroke="#E76F00"
            strokeWidth="2.5"
            strokeLinecap="round"
          />
          <path
            d="M20 35H43C43 35 42 46 31.5 46C21 46 20 35 20 35Z"
            fill="#5382A1"
          />
          <path
            d="M43 37H46.5C48.5 37 49.5 38.2 49.5 40C49.5 41.8 48.5 43 46.5 43H42.5"
            stroke="#5382A1"
            strokeWidth="2.8"
            strokeLinecap="round"
          />
          <ellipse cx="32" cy="50" rx="16" ry="3.2" fill="#5382A1" opacity="0.35" />
          <path
            d="M18 50C24 53 40 53 46 50"
            stroke="#5382A1"
            strokeWidth="2.4"
            strokeLinecap="round"
          />
        </svg>
      );
    case "spark":
      return (
        <svg viewBox="0 0 64 64" fill="none" className={dim}>
          <rect x="4" y="4" width="56" height="56" rx="14" fill="#FFF3EB" />
          <path
            d="M35.5 11L39.6 24.4L53 26.2L42.2 34.4L45.4 48L34 40.4L22.2 47.2L26 33.8L15.6 25L29.2 24.2L35.5 11Z"
            fill="#E25A1C"
          />
          <path
            d="M14 48L24.5 39.5"
            stroke="#F59E0B"
            strokeWidth="3.6"
            strokeLinecap="round"
          />
          <circle cx="34.5" cy="30.5" r="3.5" fill="#FFFFFF" />
        </svg>
      );
    case "hadoop":
      return (
        <svg viewBox="0 0 64 64" fill="none" className={dim}>
          <rect x="4" y="4" width="56" height="56" rx="14" fill="#FEF9C3" />
          <path
            d="M18 39V28C18 21.5 23.5 17 31 17H36C42.5 17 47 21.2 47 27.5V35.5C47 38.5 49 40 51 40C51 43 48.2 44.5 45.5 44.5C43 44.5 41.5 43 41 40.5H38V47H32.5V40.5H26.5V47H21V39H18Z"
            fill="#EAB308"
          />
          <path
            d="M23 23.5C20 25 18.5 28 19.5 31.5C21.8 31.8 24.5 30.2 25.5 27.5C26 25.8 25 24 23 23.5Z"
            fill="#CA8A04"
          />
          <circle cx="39.5" cy="25.5" r="2.2" fill="#1E293B" />
        </svg>
      );
    case "hbase":
      return (
        <svg viewBox="0 0 64 64" fill="none" className={dim}>
          <rect x="4" y="4" width="56" height="56" rx="14" fill="#FEF2F2" />
          <rect x="14" y="15" width="9" height="34" rx="3" fill="#B91C1C" />
          <rect x="41" y="15" width="9" height="34" rx="3" fill="#B91C1C" />
          <rect x="23" y="27.5" width="18" height="9" rx="2" fill="#EA580C" />
          <rect x="27" y="17" width="10" height="6" rx="2" fill="#F97316" opacity="0.85" />
          <rect x="27" y="41" width="10" height="6" rx="2" fill="#F97316" opacity="0.85" />
        </svg>
      );
    default:
      return (
        <div
          className={`${dim} rounded-xl bg-brand-soft text-brand flex items-center justify-center font-bold`}
        >
          {id.slice(0, 2).toUpperCase()}
        </div>
      );
  }
};

export const ServiceIcon: React.FC<{ id: string; size?: "sm" | "md" | "lg" }> = ({
  id,
  size = "sm",
}) => {
  const dim =
    size === "lg"
      ? "w-14 h-14"
      : size === "md"
      ? "w-11 h-11"
      : "w-10 h-10";

  switch (id) {
    case "mysql":
      return (
        <svg viewBox="0 0 56 56" fill="none" className={`${dim} shrink-0`}>
          <rect width="56" height="56" rx="12" fill="#E6F4FA" />
          <ellipse cx="28" cy="18" rx="14" ry="5.5" fill="#00758F" />
          <path
            d="M14 18V37C14 40 20.3 42.5 28 42.5C35.7 42.5 42 40 42 37V18"
            stroke="#00758F"
            strokeWidth="3"
            fill="#00758F"
            fillOpacity="0.14"
          />
          <path
            d="M14 27.5C14 30.5 20.3 33 28 33C35.7 33 42 30.5 42 27.5"
            stroke="#F29111"
            strokeWidth="2.6"
          />
        </svg>
      );
    case "postgresql":
      return (
        <svg viewBox="0 0 56 56" fill="none" className={`${dim} shrink-0`}>
          <rect width="56" height="56" rx="12" fill="#E8F0FC" />
          <circle cx="28" cy="26" r="13" fill="#336791" />
          <path
            d="M23 23.5C23 21.8 24.4 20.5 26 20.5H30C31.6 20.5 33 21.8 33 23.5V31C33 34.5 35.5 37 38 37"
            stroke="#FFFFFF"
            strokeWidth="2.8"
            strokeLinecap="round"
          />
          <circle cx="24.5" cy="24" r="1.6" fill="#FFFFFF" />
          <circle cx="31.5" cy="24" r="1.6" fill="#FFFFFF" />
        </svg>
      );
    case "mariadb":
      return (
        <svg viewBox="0 0 56 56" fill="none" className={`${dim} shrink-0`}>
          <rect width="56" height="56" rx="12" fill="#F4EFEA" />
          <path
            d="M13 36C18 33 22 21 29 19C35 17 40 24 43 26C39 27 36 30 34 35C29 33 22 38 13 36Z"
            fill="#8B5E3C"
          />
          <circle cx="32.5" cy="23.5" r="1.6" fill="#FFFFFF" />
        </svg>
      );
    case "redis":
      return (
        <svg viewBox="0 0 56 56" fill="none" className={`${dim} shrink-0`}>
          <rect width="56" height="56" rx="12" fill="#FDECEC" />
          <path d="M28 14L43 20.5L28 27L13 20.5L28 14Z" fill="#DC382D" />
          <path
            d="M13 27.5L28 34L43 27.5"
            stroke="#DC382D"
            strokeWidth="3.2"
            strokeLinecap="round"
            strokeLinejoin="round"
          />
          <path
            d="M13 34.5L28 41L43 34.5"
            stroke="#DC382D"
            strokeWidth="3.2"
            strokeLinecap="round"
            strokeLinejoin="round"
          />
        </svg>
      );
    case "nats":
      return (
        <svg viewBox="0 0 56 56" fill="none" className={`${dim} shrink-0`}>
          <rect width="56" height="56" rx="12" fill="#E6F7F4" />
          <rect x="13" y="15" width="30" height="22" rx="4" fill="#27AAE1" />
          <path d="M26 37L32 43V37H26Z" fill="#27AAE1" />
          <path
            d="M21 31V21L35 31V21"
            stroke="#FFFFFF"
            strokeWidth="2.8"
            strokeLinecap="round"
            strokeLinejoin="round"
          />
        </svg>
      );
    case "rabbitmq":
      return (
        <svg viewBox="0 0 56 56" fill="none" className={`${dim} shrink-0`}>
          <rect width="56" height="56" rx="12" fill="#FFF1E6" />
          <path
            d="M17 15H22V25H26V15H31V25H39C40.7 25 42 26.3 42 28V39C42 40.7 40.7 42 39 42H17C15.3 42 14 40.7 14 39V18C14 16.3 15.3 15 17 15Z"
            fill="#FF6600"
          />
          <rect x="31" y="31" width="5" height="5" rx="1.2" fill="#FFFFFF" />
        </svg>
      );
    default:
      return (
        <div
          className={`${dim} rounded-xl bg-brand-soft text-brand flex items-center justify-center font-extrabold text-xs shrink-0`}
        >
          SVC
        </div>
      );
  }
};
