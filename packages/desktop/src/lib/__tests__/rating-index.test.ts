import {
  ratingSnapshotFromEntries,
  ratingTrigramToken,
  ratingIndexGrams,
  versionedRatingEntry,
} from '@/lib/rating-index';

describe('rating index helpers', () => {
  it('encodes trigrams as distinct tokenizer-safe FTS tokens', () => {
    const trigrams = ratingIndexGrams('a b ab');
    const tokens = trigrams.map(ratingTrigramToken);
    expect(new Set(tokens).size).toBe(trigrams.length);
    expect(tokens.every((token) => /^t[0-9a-f]+$/.test(token))).toBe(true);
    expect(ratingTrigramToken('a b')).not.toBe(ratingTrigramToken('a  b'));
  });

  it('scopes colliding legacy row ids to their immutable list versions', () => {
    const input = {
      id: 'Legacy list::fide:99',
      listName: 'Legacy list',
      importedAt: 99,
      name: 'Legacy Player',
      fideId: 99,
    };
    const first = versionedRatingEntry(input);
    const second = versionedRatingEntry({ ...input, importedAt: 98 });
    expect(first.id).toBe('legacy:Legacy list:99::fide:99');
    expect(second.id).toBe('legacy:Legacy list:98::fide:99');
    expect(first.id).not.toBe(second.id);
  });

  it('preserves both versions when constructing a legacy snapshot', () => {
    const row = {
      id: 'Legacy list::fide:99',
      listName: 'Legacy list',
      importedAt: 99,
      name: 'Legacy Player',
      fideId: 99,
    };
    const snapshot = ratingSnapshotFromEntries([
      row,
      { ...row, importedAt: 98 },
    ]);
    expect(snapshot.lists).toHaveLength(2);
    expect(snapshot.entries).toHaveLength(2);
    expect(new Set(snapshot.entries.map((entry) => entry.id)).size).toBe(2);
  });
});
