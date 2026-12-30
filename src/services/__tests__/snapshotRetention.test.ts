// @vitest-environment jsdom
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { authService } from '../authService';
import { backupScheduler } from '../backupScheduler';
import { googleDriveService } from '../googleDriveService';
import { MAX_CLOUD_SNAPSHOTS, storageService } from '../storageService';
import { CloudBackupItem } from '../../types/storage';

const snapshot = (day: number): CloudBackupItem => ({
  id: `id-${day}`,
  name: `flashcodes-user-${day}.db`,
  sizeBytes: 1,
  createdAt: new Date(Date.UTC(2026, 0, day)).toISOString(),
  provider: 'google_drive',
});

const latest = snapshot(9);

describe('cloud snapshot retention', () => {
  beforeEach(() => {
    localStorage.clear();
    vi.spyOn(console, 'warn').mockImplementation(() => undefined);
    vi.spyOn(authService, 'getSession').mockReturnValue({
      user: { email: 'user@example.com' },
    } as ReturnType<typeof authService.getSession>);
    vi.spyOn(authService, 'isSessionValid').mockReturnValue(true);
    vi.spyOn(authService, 'getSecureAccessToken').mockResolvedValue('token');
    vi.spyOn(storageService, 'getDatabaseBytes').mockResolvedValue(new Uint8Array([1]));
    vi.spyOn(googleDriveService, 'uploadBackup').mockResolvedValue(latest);
  });

  afterEach(() => {
    vi.restoreAllMocks();
  });

  const mockDrive = (items: CloudBackupItem[]) => {
    vi.spyOn(googleDriveService, 'listBackups').mockResolvedValue(items);
    return vi.spyOn(googleDriveService, 'deleteBackup').mockResolvedValue(true);
  };
  const deletedIds = (spy: ReturnType<typeof mockDrive>): string[] =>
    spy.mock.calls.map(([id]) => id).sort();

  it('keeps the newest five regardless of listing order', async () => {
    const remove = mockDrive([3, 9, 1, 7, 5, 2, 8, 4, 6].map(snapshot));
    await storageService.performBackup();
    expect(MAX_CLOUD_SNAPSHOTS).toBe(5);
    expect(deletedIds(remove)).toEqual(['id-1', 'id-2', 'id-3', 'id-4']);
  });

  it('counts the new upload even when the listing does not include it yet', async () => {
    const remove = mockDrive([8, 7, 6, 5, 4].map(snapshot));
    await storageService.performBackup();
    expect(deletedIds(remove)).toEqual(['id-4']);
  });

  it('deletes nothing at or below the limit', async () => {
    const remove = mockDrive([9, 8, 7, 6, 5].map(snapshot));
    await storageService.performBackup();
    expect(remove).not.toHaveBeenCalled();
  });

  it('deletes nothing when the upload fails', async () => {
    const remove = mockDrive([8, 7, 6, 5, 4, 3].map(snapshot));
    vi.spyOn(googleDriveService, 'uploadBackup').mockRejectedValue(new Error('offline'));
    await expect(storageService.performBackup()).rejects.toThrow('offline');
    expect(remove).not.toHaveBeenCalled();
  });

  it('still reports success when listing or deleting fails', async () => {
    const remove = mockDrive([9, 8, 7, 6, 5, 4, 3].map(snapshot));
    remove.mockRejectedValueOnce(new Error('delete failed'));
    await expect(storageService.performBackup()).resolves.toEqual(latest);
    expect(remove).toHaveBeenCalledTimes(2);

    vi.spyOn(googleDriveService, 'listBackups').mockRejectedValue(new Error('list failed'));
    await expect(storageService.performBackup()).resolves.toEqual(latest);
    expect(storageService.getConfig().lastBackupStatus).toBe('success');
  });

  it('notifies listeners after an automatic backup until they unsubscribe', async () => {
    mockDrive([latest]);
    const listener = vi.fn();
    const unsubscribe = backupScheduler.onBackupComplete(listener);
    await backupScheduler.checkAndExecute();
    expect(listener).toHaveBeenCalledTimes(1);

    unsubscribe();
    localStorage.clear();
    await backupScheduler.checkAndExecute();
    expect(listener).toHaveBeenCalledTimes(1);
  });
});
