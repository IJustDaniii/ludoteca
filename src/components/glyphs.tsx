// Iconos del marco y de la ficha, dibujados a la medida de la referencia.
const G = {
  logo: <><circle cx="8" cy="8" r="8" /><circle cx="10.4" cy="6" r="2.6" fill="none" stroke="var(--frame)" strokeWidth="1.3" /><circle cx="5.6" cy="10.6" r="1.9" fill="none" stroke="var(--frame)" strokeWidth="1.2" /><path d="M0 7.6l5.2 2.2" stroke="var(--frame)" strokeWidth="1.4" /></>,
  left: <path d="M7.5 1.5L1 8l6.5 6.500 1.7-1.7L5.700 9.300H15V6.700H5.700l3.500-3.500z" />,
  right: <path d="M8.500 1.500L15 8l-6.500 6.500-1.700-1.700 3.500-3.500H1V6.700h9.300L6.800 3.200z" />,
  chevron: <path d="M3 5.500l5 5 5-5" fill="none" stroke="currentColor" strokeWidth="1.800" />,
  chevronUp: <path d="M3.500 7.500L8 3.500l4.500 4M3.500 12L8 8l4.500 4" fill="none" stroke="currentColor" strokeWidth="1.500" />,
  grid: <path d="M1 1h6v6H1zM9 1h6v6H9zM1 9h6v6H1zM9 9h6v6H9z" />,
  clock: <path d="M8 1.500a6.500 6.500 0 1 0 0 13 6.500 6.500 0 0 0 0-13zM8 4v4.300l2.600 1.500" fill="none" stroke="currentColor" strokeWidth="1.400" />,
  clockFill: <><circle cx="8" cy="8" r="7.500" /><path d="M8 3.500V8.300l3 2" fill="none" stroke="var(--cut)" strokeWidth="1.800" /></>,
  ready: <><circle cx="8" cy="8" r="6.500" fill="none" stroke="currentColor" strokeWidth="1.400" /><path d="M6.500 5l4.500 3-4.500 3z" /></>,
  search: <path d="M6.500 1.500a5 5 0 1 0 0 10 5 5 0 0 0 0-10zM10.300 10.300L15 15" fill="none" stroke="currentColor" strokeWidth="1.700" />,
  filter: <path d="M1 3h14v2H1zM3.500 7h9v2h-9zM6 11h4v2H6z" />,
  play: <path d="M3 1l11 7-11 7z" />,
  caret: <path d="M2 5h12l-6 7z" />,
  cloud: <><path d="M4 13.500a3.700 3.700 0 0 1-.5-7.300 4.600 4.600 0 0 1 9 .3A3.500 3.500 0 0 1 12 13.500z" /><path d="M5.500 9l1.800 1.800L10.800 7.300" fill="none" stroke="var(--cut)" strokeWidth="1.500" /></>,
  medal: <><circle cx="8" cy="5" r="4.800" fill="#1a9fff" /><circle cx="8" cy="5" r="2.300" fill="#ffc83d" /><path d="M3.500 10.500h3.200L6 14 4.700 12.800 3 13.300zM12.500 10.500H9.300L10 14l1.300-1.200 1.700.5z" fill="#1a9fff" /></>,
  ribbon: <><path d="M8 .5l1.6 1.200 2-.2.700 1.900 1.700 1.1-.6 1.900.6 1.900-1.700 1.100-.7 1.900-2-.2L8 12.300 6.400 11.100l-2 .2-.7-1.9L2 8.300l.6-1.900L2 4.500l1.7-1.1.7-1.9 2 .2zM8 4a2.400 2.400 0 1 0 0 4.800A2.400 2.400 0 0 0 8 4z" fillRule="evenodd" /><path d="M5 12.500h6v1.200H5zM4 14.500h8V16H4z" /></>,
  gear: <path d="M6.8 1h2.400l.4 2 .9.400 1.7-1.2 1.7 1.7-1.2 1.7.4.900 2 .4v2.400l-2 .4-.4.900 1.2 1.7-1.7 1.7-1.7-1.2-.9.4-.4 2H6.800l-.4-2-.9-.4-1.7 1.2-1.7-1.7 1.2-1.7-.4-.9-2-.4V6.9l2-.4.4-.9-1.2-1.7 1.7-1.7 1.7 1.2.9-.4zM8 5.7a2.300 2.300 0 1 0 0 4.600 2.300 2.300 0 0 0 0-4.6z" fillRule="evenodd" />,
  info: <path d="M8 1a7 7 0 1 0 0 14A7 7 0 0 0 8 1zM6.800 3.800h2.400v2H6.8zM6.800 7h2.400v5H6.8z" fillRule="evenodd" />,
  heart: <path d="M8 14.500S1 10.300 1 5.700A3.700 3.700 0 0 1 8 3.800a3.700 3.700 0 0 1 7 1.9c0 4.6-7 8.8-7 8.8z" />,
  thumbUp: <path d="M1 7h3v8H1zM5 7l3-6c1.500 0 2.300 1 2 2.500L9.500 6H14c1 0 1.500.900 1.300 1.800l-1.500 6c-.2.700-.8 1.200-1.500 1.200H5z" />,
  thumbDown: <path d="M1 1h3v8H1zM5 9l3 6c1.500 0 2.300-1 2-2.500L9.500 10H14c1 0 1.500-.9 1.3-1.800l-1.500-6C13.600 1.500 13 1 12.3 1H5z" />,
  comment: <path d="M1 2h14v9H9l-3.500 3v-3H1z" />,
  wrench: <path d="M2 1l3 1 1.500 3L11 9.500a3.200 3.200 0 0 1 4 4l-2-1-1.500 1.500 1 2a3.200 3.200 0 0 1-4-4L4 7.500 1.800 6 1 3zM14.800 3.200A4 4 0 0 1 10 8L5 14a2 2 0 0 1-3-3l6-5a4 4 0 0 1 4.800-4.8L10.5 3.500l2 2z" />,
  megaphone: <path d="M1 6h3l6-4v12l-6-4H3.500l1 5H2.500L1.500 10H1zM11.500 5a3.500 3.500 0 0 1 0 6zM12.500 2.500a6 6 0 0 1 0 11" />,
  bell: <path d="M8 1a1.300 1.300 0 0 1 1.300 1.300C11.500 3 12.500 4.800 12.500 7c0 3 .8 4 1.700 4.800H1.8C2.700 11 3.500 10 3.500 7c0-2.200 1-4 3.200-4.700A1.300 1.300 0 0 1 8 1zM6 13h4a2 2 0 0 1-4 0z" />,
  monitor: <path d="M1.500 2.500h13v8.500h-13zM6 13.500h4M8 11v2.500" fill="none" stroke="currentColor" strokeWidth="1.500" />,
  min: <path d="M2 8h12" stroke="currentColor" strokeWidth="1.200" />,
  max: <path d="M2.500 2.500h11v11h-11z" fill="none" stroke="currentColor" strokeWidth="1.200" />,
  restore: <path d="M2.500 5.500h8v8h-8zM5.500 5V2.500h8v8H11" fill="none" stroke="currentColor" strokeWidth="1.200" />,
  close: <path d="M2.500 2.500l11 11M13.500 2.500l-11 11" stroke="currentColor" strokeWidth="1.300" />,
  plusBox: <path d="M1 1h14v14H1zM7 4v3H4v2h3v3h2V9h3V7H9V4z" fillRule="evenodd" />,
  download: <path d="M1 1h14v14H1zM7 3v5.500L4.800 6.300 3.600 7.500 8 11.900l4.4-4.4-1.2-1.2L9 8.500V3zM4 12.5h8V14H4z" fillRule="evenodd" />,
  people: <path d="M1 1h14v14H1zM5.5 4a1.900 1.900 0 1 0 0 3.8 1.900 1.900 0 0 0 0-3.800zM10.800 4.800a1.6 1.6 0 1 0 0 3.2 1.6 1.6 0 0 0 0-3.2zM2.500 12.500h6c0-5-6-5-6 0zM9 9c2.5-1.500 4.5.5 4.5 3.500H10z" fillRule="evenodd" />,
} as const;

export function G16({ name, size = 16, className }: { name: keyof typeof G; size?: number; className?: string }) {
  return (
    <svg className={className} width={size} height={size} viewBox="0 0 16 16" fill="currentColor" aria-hidden="true">
      {G[name]}
    </svg>
  );
}
