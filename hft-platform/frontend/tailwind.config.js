/** @type {import('tailwindcss').Config} */
export default {
  content: [
    "./index.html",
    "./src/**/*.{js,ts,jsx,tsx}",
  ],
  theme: {
    extend: {
      colors: {
        yandex: {
          yellow: '#FFCC00',
          'yellow-hover': '#E6B800',
          black: '#000000',
          gray: '#F5F5F5',
          'gray-dark': '#E0E0E0',
          dark: '#1A1A1A',
          'dark-light': '#2A2A2A',
          text: '#333333',
          'text-light': '#666666',
        },
        trading: {
          green: '#00C853',
          'green-light': '#00E676',
          red: '#FF3D00',
          'red-light': '#FF5722',
        }
      },
      fontFamily: {
        sans: ['Inter', 'Roboto', 'system-ui', '-apple-system', 'sans-serif'],
        mono: ['JetBrains Mono', 'Fira Code', 'monospace'],
      },
      borderRadius: {
        'yandex': '4px',
        'yandex-lg': '8px',
      },
      boxShadow: {
        'yandex': '0 1px 3px rgba(0, 0, 0, 0.12), 0 1px 2px rgba(0, 0, 0, 0.24)',
        'yandex-hover': '0 3px 6px rgba(0, 0, 0, 0.15), 0 2px 4px rgba(0, 0, 0, 0.12)',
      },
      spacing: {
        '18': '4.5rem',
      }
    },
  },
  plugins: [],
}
