/** Cap kelingking bertinta: 13 cincin lonjong terputus-putus. */
export function CapJari() {
  const cincin = Array.from({ length: 13 }, (_, n) => n + 1);
  return (
    <svg className="jari" viewBox="0 -12 190 242" role="img" aria-label="Cap sidik jari tinta ungu">
      {cincin.map((i) => (
        <ellipse
          key={i}
          cx="95"
          cy={118 - i * 1.5}
          rx={i * 6.4}
          ry={i * 8.4}
          transform={`rotate(${(Math.sin(i) * 4).toFixed(2)} 95 115)`}
          strokeDasharray={`${30 + i * 7} ${5 + (i % 3) * 3} ${12 + i * 3} 4`}
        />
      ))}
    </svg>
  );
}
