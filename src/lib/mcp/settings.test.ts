import { describe, it, expect } from 'vitest';
import {
    claudeCodeCommand,
    claudeDesktopConfig,
    codexCommand,
    codexConfig,
    connectedLine,
    cursorConfig,
    launchLine,
    MCP_CLIENTS,
    setupFor,
    vscodeCommand,
    vscodeConfig,
} from './settings';

describe('launchLine', () => {
    it('quotes a path with a space in it, and nothing else', () => {
        expect(
            launchLine({ access: 'off', command: '/opt/oyot/oyot', args: ['--mcp'], clients: 0 }),
        ).toBe('/opt/oyot/oyot --mcp');
        expect(
            launchLine({
                access: 'off',
                command: 'C:\\Program Files\\Oyot\\oyot.exe',
                args: ['--mcp'],
                clients: 0,
            }),
        ).toBe('"C:\\\\Program Files\\\\Oyot\\\\oyot.exe" --mcp');
    });
});

const mac = {
    access: 'read_only' as const,
    command: '/Applications/Oyot.app/Contents/MacOS/oyot',
    args: ['--mcp'],
    clients: 0,
};

describe('a path with spaces and a quote', () => {
    const odd = {
        access: 'off' as const,
        command: "C:\\Program Files\\O'yot\\oyot.exe",
        args: ['--mcp'],
        clients: 0,
    };

    it('stays whole in each format', () => {
        expect(JSON.parse(cursorConfig(odd)).mcpServers.oyot.command).toBe(odd.command);
        expect(JSON.parse(vscodeConfig(odd)).servers.oyot.command).toBe(odd.command);
        expect(codexConfig(odd)).toContain('command = "C:\\\\Program Files\\\\O\'yot\\\\oyot.exe"');
        expect(codexCommand(odd)).toBe(
            'codex mcp add oyot -- "C:\\\\Program Files\\\\O\'yot\\\\oyot.exe" --mcp',
        );
        // The JSON sits in single quotes, so the quote is closed, escaped, reopened.
        expect(vscodeCommand(odd)).toContain("O'\\''yot");
    });
});

describe('setting up an assistant', () => {
    it('gives Claude Desktop a config naming this binary', () => {
        expect(JSON.parse(claudeDesktopConfig(mac))).toEqual({
            mcpServers: { oyot: { command: mac.command, args: ['--mcp'] } },
        });
    });

    it('gives Claude Code a command adding it for this user', () => {
        expect(claudeCodeCommand(mac)).toBe(
            'claude mcp add --scope user oyot -- /Applications/Oyot.app/Contents/MacOS/oyot --mcp',
        );
    });

    it('gives Cursor the same file as Claude Desktop', () => {
        expect(JSON.parse(cursorConfig(mac))).toEqual({
            mcpServers: { oyot: { command: mac.command, args: ['--mcp'] } },
        });
    });

    it('gives VS Code a stdio server under servers', () => {
        expect(JSON.parse(vscodeConfig(mac))).toEqual({
            servers: { oyot: { type: 'stdio', command: mac.command, args: ['--mcp'] } },
        });
        expect(vscodeCommand(mac)).toBe(
            `code --add-mcp '{"name":"oyot","type":"stdio","command":"${mac.command}","args":["--mcp"]}'`,
        );
    });

    it('gives Codex a command and a config table', () => {
        expect(codexCommand(mac)).toBe(
            'codex mcp add oyot -- /Applications/Oyot.app/Contents/MacOS/oyot --mcp',
        );
        expect(codexConfig(mac)).toBe(
            '[mcp_servers.oyot]\ncommand = "/Applications/Oyot.app/Contents/MacOS/oyot"\nargs = ["--mcp"]',
        );
    });

    it('offers one setup per client, each naming the binary', () => {
        for (const { value } of MCP_CLIENTS) {
            const { steps, snippets } = setupFor(value, mac);
            expect(steps).not.toBe('');
            expect(snippets.length).toBeGreaterThan(0);
            for (const snippet of snippets) expect(snippet.text).toContain(mac.command);
        }
    });

    it('says how many are connected', () => {
        expect([0, 1, 2].map(connectedLine)).toEqual([
            'No assistant is connected',
            '1 assistant is connected',
            '2 assistants are connected',
        ]);
    });
});
