const MANA_COLORS: Record<string, string> = {
  '{W}': 'bg-yellow-100 text-yellow-900',
  '{U}': 'bg-blue-400 text-blue-950',
  '{B}': 'bg-gray-800 text-gray-200',
  '{R}': 'bg-red-500 text-red-100',
  '{G}': 'bg-green-600 text-green-100',
  '{X}': 'bg-gray-500 text-white',
}

export default function ManaSymbols({ cost }: { cost: string }) {
  if (!cost) return null
  const symbols = cost.match(/\{[^}]+\}/g) || []

  return (
    <span className="inline-flex gap-0.5">
      {symbols.map((sym, i) => {
        const colorClass = MANA_COLORS[sym] || 'bg-gray-500 text-white'
        const label = sym.replace(/[{}]/g, '')
        return (
          <span
            key={i}
            className={`inline-flex items-center justify-center w-4 h-4 rounded-full text-[9px] font-bold ${colorClass}`}
          >
            {label}
          </span>
        )
      })}
    </span>
  )
}
