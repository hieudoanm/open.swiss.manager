import { test, expect } from '@playwright/test';
import path from 'path';

test.afterEach(async ({ page }, testInfo) => {
  const screenshotPath = path.join(
    __dirname,
    'images',
    `${testInfo.title.replace(/[^a-zA-Z0-9]/g, '-').toLowerCase()}.png`
  );
  await page.screenshot({ path: screenshotPath, fullPage: true });
});

test('loads create page', async ({ page }) => {
  await page.goto('/create');
  await expect(page.locator('text=Basic Info').first()).toBeVisible();
});

test('has name input', async ({ page }) => {
  await page.goto('/create');
  await expect(
    page.locator('input[placeholder="Tournament name"]').first()
  ).toBeVisible();
});

test('has description textarea', async ({ page }) => {
  await page.goto('/create');
  await expect(
    page.locator('textarea[placeholder*="description"]').first()
  ).toBeVisible();
});

test('has format selector', async ({ page }) => {
  await page.goto('/create');
  await expect(page.locator('text=Single Elimination').first()).toBeVisible();
  await expect(
    page.getByText('Round Robin', { exact: true }).first()
  ).toBeVisible();
  await expect(page.locator('text=Swiss System').first()).toBeVisible();
});

test('has max participants buttons', async ({ page }) => {
  await page.goto('/create');
  await expect(page.locator('button:has-text("4")').first()).toBeVisible();
  await expect(page.locator('button:has-text("8")').first()).toBeVisible();
  await expect(page.locator('button:has-text("16")').first()).toBeVisible();
  await expect(page.locator('button:has-text("32")').first()).toBeVisible();
  await expect(page.locator('button:has-text("64")').first()).toBeVisible();
});

test('has start date input', async ({ page }) => {
  await page.goto('/create');
  // The form has start, end, and age-cutoff date inputs; assert the first.
  await expect(page.locator('input[type="date"]').first()).toBeVisible();
});

test('has Cancel button', async ({ page }) => {
  await page.goto('/create');
  await expect(page.locator('button:has-text("Cancel")').first()).toBeVisible();
});

test('has Create button', async ({ page }) => {
  await page.goto('/create');
  await expect(page.locator('button:has-text("Create")').first()).toBeVisible();
});

test('can fill tournament name', async ({ page }) => {
  await page.goto('/create');
  await page
    .locator('input[placeholder="Tournament name"]')
    .first()
    .fill('My Tournament');
  await expect(
    page.locator('input[placeholder="Tournament name"]').first()
  ).toHaveValue('My Tournament');
});

test('can fill description', async ({ page }) => {
  await page.goto('/create');
  await page
    .locator('textarea[placeholder*="description"]')
    .first()
    .fill('Test description');
});

test('can select format', async ({ page }) => {
  await page.goto('/create');
  await page.getByText('Round Robin', { exact: true }).click();
});

test('can select max participants', async ({ page }) => {
  await page.goto('/create');
  await page.locator('button:has-text("16")').click();
});

test('can create tournament', async ({ page }) => {
  await page.goto('/create');
  await page
    .locator('input[placeholder="Tournament name"]')
    .first()
    .fill('Test Tournament');
  await page.locator('button:has-text("Create")').first().click();
  await expect(
    page.locator('td:has-text("Test Tournament")').first()
  ).toBeVisible({ timeout: 15_000 });
});

test('cancel navigates back', async ({ page }) => {
  await page.goto('/');
  await page.goto('/create');
  await page.locator('button:has-text("Cancel")').first().click();
  await expect(page.getByPlaceholder(/Search tournaments/)).toBeVisible();
});
