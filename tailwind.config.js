/** @type {import('tailwindcss').Config} */
module.exports = {
  content: ['./src/renderer/**/*.{ts,tsx,html}'],
  theme: {
    extend: {
      colors: {
        // Material You dynamic color tokens (set at runtime via CSS vars)
        primary: 'rgba(var(--md-primary-rgb), <alpha-value>)',
        'on-primary': 'rgba(var(--md-on-primary-rgb), <alpha-value>)',
        'primary-container': 'rgba(var(--md-primary-container-rgb), <alpha-value>)',
        'on-primary-container': 'rgba(var(--md-on-primary-container-rgb), <alpha-value>)',
        secondary: 'rgba(var(--md-secondary-rgb), <alpha-value>)',
        'secondary-container': 'rgba(var(--md-secondary-container-rgb), <alpha-value>)',
        tertiary: 'rgba(var(--md-tertiary-rgb), <alpha-value>)',
        'tertiary-container': 'rgba(var(--md-tertiary-container-rgb), <alpha-value>)',
        surface: 'rgba(var(--md-surface-rgb), <alpha-value>)',
        'surface-variant': 'rgba(var(--md-surface-variant-rgb), <alpha-value>)',
        'on-surface': 'rgba(var(--md-on-surface-rgb), <alpha-value>)',
        'on-surface-variant': 'rgba(var(--md-on-surface-variant-rgb), <alpha-value>)',
        'surface-container': 'rgba(var(--md-surface-container-rgb), <alpha-value>)',
        'surface-container-high': 'rgba(var(--md-surface-container-high-rgb), <alpha-value>)',
        'surface-container-highest': 'rgba(var(--md-surface-container-highest-rgb), <alpha-value>)',
        outline: 'rgba(var(--md-outline-rgb), <alpha-value>)',
        'outline-variant': 'rgba(var(--md-outline-variant-rgb), <alpha-value>)',
        error: 'rgba(var(--md-error-rgb), <alpha-value>)',
      },
      fontFamily: {
        sans: ['Google Sans', 'Noto Sans', 'system-ui', 'sans-serif'],
      },
      borderRadius: {
        xs: '4px',
        sm: '8px',
        md: '12px',
        lg: '16px',
        xl: '28px',
        full: '9999px',
      },
    },
  },
  plugins: [],
};
