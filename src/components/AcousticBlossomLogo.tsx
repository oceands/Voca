import React from 'react';

interface AcousticBlossomLogoProps {
  size?: number;
  animated?: boolean;
  className?: string;
}

export const AcousticBlossomLogo: React.FC<AcousticBlossomLogoProps> = ({
  size = 36,
  animated = true,
  className = '',
}) => {
  const uid = React.useId().replace(/:/g, '');
  const bgId = `voca-bg-${uid}`;
  const rimId = `voca-rim-${uid}`;
  const orbId = `voca-orb-${uid}`;
  const sheenId = `voca-sheen-${uid}`;
  const maskId = `voca-mask-${uid}`;

  return (
    <svg
      xmlns="http://www.w3.org/2000/svg"
      viewBox="0 0 128 128"
      width={size}
      height={size}
      className={className}
      role="img"
      aria-label="Voca Acoustic Blossom logo"
    >
      <defs>
        <linearGradient id={bgId} x1="0%" y1="0%" x2="0%" y2="100%">
          <stop offset="0%" style={{ stopColor: 'var(--voca-logo-bg-start)' }} />
          <stop offset="100%" style={{ stopColor: 'var(--voca-logo-bg-end)' }} />
        </linearGradient>
        <linearGradient id={rimId} x1="0%" y1="0%" x2="0%" y2="100%">
          <stop offset="0%" style={{ stopColor: 'var(--voca-logo-rim-start)' }} />
          <stop offset="100%" style={{ stopColor: 'var(--voca-logo-rim-end)' }} />
        </linearGradient>
        <linearGradient id={orbId} x1="12%" y1="10%" x2="88%" y2="92%">
          <stop offset="0%" style={{ stopColor: 'var(--voca-logo-orb-start)' }} />
          <stop offset="56%" style={{ stopColor: 'var(--voca-logo-orb-mid)' }} />
          <stop offset="100%" style={{ stopColor: 'var(--voca-logo-orb-end)' }} />
        </linearGradient>
        <radialGradient id={sheenId} cx="38%" cy="30%" r="65%">
          <stop offset="0%" stopColor="#FFFFFF" stopOpacity="0.26" />
          <stop offset="55%" stopColor="#FFFFFF" stopOpacity="0.04" />
          <stop offset="100%" stopColor="#FFFFFF" stopOpacity="0" />
        </radialGradient>
        <mask id={maskId}>
          <rect x="0" y="0" width="128" height="128" fill="#FFFFFF" />
          <path
            d="M 64 35 C 67 52 76 61 93 64 C 76 67 67 76 64 93 C 61 76 52 67 35 64 C 52 61 61 52 64 35 Z"
            fill="#000000"
          >
            {animated && (
              <animate
                attributeName="d"
                values="M 64 35 C 67 52 76 61 93 64 C 76 67 67 76 64 93 C 61 76 52 67 35 64 C 52 61 61 52 64 35 Z; M 64 32 C 67.5 51 77 60.5 96 64 C 77 67.5 67.5 77 64 96 C 60.5 77 51 67.5 32 64 C 51 60.5 60.5 51 64 32 Z; M 64 37 C 66.5 53 75 61.5 91 64 C 75 66.5 66.5 75 64 91 C 61.5 75 53 66.5 37 64 C 53 61.5 61.5 53 64 37 Z; M 64 35 C 67 52 76 61 93 64 C 76 67 67 76 64 93 C 61 76 52 67 35 64 C 52 61 61 52 64 35 Z"
                dur="2.6s"
                repeatCount="indefinite"
                calcMode="spline"
                keyTimes="0; 0.35; 0.72; 1"
                keySplines="0.45 0 0.55 1; 0.45 0 0.55 1; 0.45 0 0.55 1"
              />
            )}
          </path>
        </mask>
      </defs>

      <rect x="6" y="6" width="116" height="116" rx="28" fill={`url(#${bgId})`} />
      <rect
        x="6.5"
        y="6.5"
        width="115"
        height="115"
        rx="27.5"
        fill="none"
        stroke={`url(#${rimId})`}
        strokeWidth="1"
      />

      <g mask={`url(#${maskId})`}>
        <path
          d="M 64 21 C 89 21 107 37 107 62 C 107 85 88 106 64 106 C 40 106 21 85 21 62 C 21 37 39 21 64 21 Z"
          fill={`url(#${orbId})`}
        >
          {animated && (
            <animate
              attributeName="d"
              values="M 64 21 C 89 21 107 37 107 62 C 107 85 88 106 64 106 C 40 106 21 85 21 62 C 21 37 39 21 64 21 Z; M 67 23 C 92 23 109 36 109 60 C 109 84 86 105 61 105 C 37 105 23 88 23 66 C 23 41 42 23 67 23 Z; M 64 19 C 87 19 103 39 103 64 C 103 89 87 108 64 108 C 41 108 25 89 25 64 C 25 39 41 19 64 19 Z; M 61 23 C 86 23 105 41 105 66 C 105 88 91 105 67 105 C 42 105 19 84 19 60 C 19 36 36 23 61 23 Z; M 64 21 C 89 21 107 37 107 62 C 107 85 88 106 64 106 C 40 106 21 85 21 62 C 21 37 39 21 64 21 Z"
              dur="5.2s"
              repeatCount="indefinite"
              calcMode="spline"
              keyTimes="0; 0.25; 0.5; 0.75; 1"
              keySplines="0.45 0 0.55 1; 0.45 0 0.55 1; 0.45 0 0.55 1; 0.45 0 0.55 1"
            />
          )}
        </path>
        <circle cx="64" cy="64" r="46" fill={`url(#${sheenId})`} />
      </g>

      <path
        d="M 64 35 C 67 52 76 61 93 64 C 76 67 67 76 64 93 C 61 76 52 67 35 64 C 52 61 61 52 64 35 Z"
        fill="none"
        style={{ stroke: 'var(--voca-logo-star-stroke)' }}
        strokeWidth="0.9"
      >
        {animated && (
          <animate
            attributeName="d"
            values="M 64 35 C 67 52 76 61 93 64 C 76 67 67 76 64 93 C 61 76 52 67 35 64 C 52 61 61 52 64 35 Z; M 64 32 C 67.5 51 77 60.5 96 64 C 77 67.5 67.5 77 64 96 C 60.5 77 51 67.5 32 64 C 51 60.5 60.5 51 64 32 Z; M 64 37 C 66.5 53 75 61.5 91 64 C 75 66.5 66.5 75 64 91 C 61.5 75 53 66.5 37 64 C 53 61.5 61.5 53 64 37 Z; M 64 35 C 67 52 76 61 93 64 C 76 67 67 76 64 93 C 61 76 52 67 35 64 C 52 61 61 52 64 35 Z"
            dur="2.6s"
            repeatCount="indefinite"
            calcMode="spline"
            keyTimes="0; 0.35; 0.72; 1"
            keySplines="0.45 0 0.55 1; 0.45 0 0.55 1; 0.45 0 0.55 1"
          />
        )}
      </path>

      <circle cx="64" cy="64" r="5.8" style={{ fill: 'var(--voca-logo-core)' }}>
        {animated && (
          <animate
            attributeName="r"
            values="5.6; 6.7; 5.1; 5.6"
            dur="2.6s"
            repeatCount="indefinite"
            calcMode="spline"
            keyTimes="0; 0.35; 0.72; 1"
            keySplines="0.45 0 0.55 1; 0.45 0 0.55 1; 0.45 0 0.55 1"
          />
        )}
      </circle>
    </svg>
  );
};
