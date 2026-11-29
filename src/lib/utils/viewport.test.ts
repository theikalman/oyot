import { describe, expect, it } from 'vitest';
import { PHONE_MAX, sizeFor, TABLET_MAX } from './viewportSizes';

describe('sizeFor', () => {
    it('draws a phone below 700px', () => {
        expect(sizeFor(390)).toBe('phone');
        expect(sizeFor(PHONE_MAX)).toBe('phone');
    });

    it('draws a tablet from 700 to 1199px', () => {
        expect(sizeFor(PHONE_MAX + 1)).toBe('tablet');
        expect(sizeFor(1180)).toBe('tablet');
        expect(sizeFor(TABLET_MAX)).toBe('tablet');
    });

    it('draws a desktop from 1200px', () => {
        expect(sizeFor(TABLET_MAX + 1)).toBe('desktop');
        expect(sizeFor(1440)).toBe('desktop');
    });
});
