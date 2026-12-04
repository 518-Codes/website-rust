import inertia from '@inertiajs/vite';
import tailwindcss from '@tailwindcss/vite';
import { wgslVitePlugin } from '@vgpu/wgsl/loader-vite';
import react from '@vitejs/plugin-react';
import laravel from 'laravel-vite-plugin';
import { defineConfig, lazyPlugins } from 'vite-plus';

export default defineConfig({
    lint: {
        ignorePatterns: ['public/**', 'bootstrap/ssr/**', 'storage/**', 'target/**'],
        options: { denyWarnings: true, typeAware: true, typeCheck: true },
    },
    fmt: {
        printWidth: 120,
        tabWidth: 4,
        singleQuote: true,
        // public/region-sandbox holds generated map data; the map page template and Scramble's
        // OpenAPI export are copied as is.
        ignorePatterns: [
            '**/*.md',
            'resources/views/**',
            'public/**',
            'scripts/region-sandbox/index.template.html',
            'resources/api/openapi.json',
        ],
    },
    plugins: lazyPlugins(() => [
        laravel({
            input: ['resources/js/app.tsx', 'resources/css/site.css', 'resources/js/region-sandbox/boot.js'],
            refresh: ['resources/views/**'],
            // The Rust server uses HTTP by default.
            detectTls: false,
        }),
        inertia(),
        react(),
        tailwindcss(),
        wgslVitePlugin(),
    ]),
    server: {
        host: 'localhost',
        // The app writes to storage/ and Cargo to target/: neither is a change to the frontend.
        watch: { ignored: ['**/storage/**', '**/target/**'] },
    },
});
