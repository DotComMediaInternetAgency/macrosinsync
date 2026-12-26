import { useId } from "react";
import { Achievement } from "../types";

/** Light and dark, from the first step of a family to its last. */
const METALS = [
  ["#eeb184", "#94532a"],
  ["#eef1f5", "#7d8794"],
  ["#ffdc7a", "#b47c12"],
  ["#c9f4ff", "#3f86b8"],
  ["#a5f0c4", "#14804a"],
  ["#d3b8ff", "#5f35b0"],
  ["#ffa9bd", "#b0143c"],
  ["#ffffff", "#5aa9e6"],
] as const;

const HEXAGON = "50,3 90.7,26.5 90.7,73.5 50,97 9.3,73.5 9.3,26.5";
const OCTAGON = "31,4 69,4 96,31 96,69 69,96 31,96 4,69 4,31";

/** One-offs take their group's colour, the same every time. */
function colours(item: Achievement) {
  if (item.levels > 1) {
    return METALS[Math.floor((item.level / item.levels) * METALS.length)];
  }
  const hash = [...item.group].reduce((sum, letter) => sum + letter.charCodeAt(0), 0);
  return METALS[hash % METALS.length];
}

/**
 * A medal with the achievement's own picture: a hexagon for a step of a family,
 * an octagon for a one-off. In colour once earned, filling up before.
 */
export function AchievementBadge({ item, size = 64 }: { item: Achievement; size?: number }) {
  const gradient = useId();
  const [light, dark] = colours(item);
  const points = item.levels > 1 ? HEXAGON : OCTAGON;
  const progress = Math.min(1, item.progress / item.target);

  return (
    <svg
      className={`badge ${item.unlocked ? "unlocked" : "locked"}`}
      width={size}
      height={size}
      viewBox="0 0 100 100"
      aria-hidden="true"
    >
      {item.unlocked ? (
        <>
          <defs>
            <linearGradient id={gradient} x1="0" y1="0" x2="1" y2="1">
              <stop offset="0" stopColor={light} />
              <stop offset="1" stopColor={dark} />
            </linearGradient>
          </defs>
          <polygon points={points} fill={`url(#${gradient})`} stroke={dark} strokeWidth="2" strokeLinejoin="round" />
          <circle cx="50" cy="50" r="31" fill="#1c1a17" stroke={light} strokeWidth="1.5" />
        </>
      ) : (
        <>
          <polygon className="badge-ring" points={points} strokeWidth="5" strokeLinejoin="round" />
          {progress > 0 && (
            <polygon
              points={points}
              fill="none"
              stroke="var(--amber)"
              strokeWidth="5"
              strokeLinejoin="round"
              pathLength={100}
              strokeDasharray={`${progress * 100} 100`}
            />
          )}
        </>
      )}
      <text className="badge-art" x="50" y="52" textAnchor="middle" dominantBaseline="central" fontSize="38">
        {item.art}
      </text>
      {item.levels > 1 && (
        <g>
          <rect x="33" y="78" width="34" height="18" rx="9" fill={item.unlocked ? dark : "var(--surface-high)"} />
          <text
            x="50"
            y="87.5"
            textAnchor="middle"
            dominantBaseline="central"
            fontSize="12"
            fontWeight="700"
            fill={item.unlocked ? "#fff" : "var(--text-muted)"}
          >
            {item.level + 1}
          </text>
        </g>
      )}
    </svg>
  );
}
