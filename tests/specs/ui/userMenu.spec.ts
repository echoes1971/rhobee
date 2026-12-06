import { test, expect } from '@playwright/test';
import { LoginPage } from './helpers/loginPage';
import { NavBar } from './helpers/navBar';

let loginPage: LoginPage;
let navBar: NavBar;

test.beforeEach(async ({ page }) => {
    loginPage = new LoginPage(page);
    navBar = new NavBar(page);
    await loginPage.goto();

    await loginPage.fillUsername('anonymous');
    await loginPage.fillPassword('noPasswordForAnonymous');
    await loginPage.clickLoginButton();

    // Verify login succeeded
    await expect(page).not.toHaveURL(/.*\/login/);
    await expect.poll(async () => page.evaluate(() => localStorage.getItem('token'))).not.toBeNull();
});

// test.afterEach(async ({ page }) => {
//     // Logout after each test to ensure clean state
//     await navBar.logout();
//     await expect(navBar.getLoginButton()).toBeVisible();
//     const token = await page.evaluate(() => localStorage.getItem('token'));
//     expect(token).toBeNull();
// });

test.describe('Frontend UI - User Menu', () => {
    test('should display user menu with profile option when logged in', async ({ page }) => {
        // Test: User menu should show profile option when user is logged in
        // Expected behavior: After login, username dropdown should be visible with profile option

        // Step 1: Navigate to home to ensure navbar is visible
        await page.goto('/');
        await page.waitForLoadState('networkidle');

        // Step 2: click on username dropdown to reveal profile option (if applicable)
        await navBar.clickUsernameDropdown();

        // Step 3: Verify profile button is visible in dropdown
        const profileButton = navBar.getProfileButton();
        await expect(profileButton).toBeVisible();
    });

    test('should display profile page when clicking on profile option in user menu', async ({ page }) => {
        // Test: Clicking on profile option in user menu should navigate to profile page
        // Expected behavior: After login, clicking profile in dropdown should navigate to /profile

        // Step 1: Login
        await loginPage.goto();

        await loginPage.fillUsername('anonymous');
        await loginPage.fillPassword('noPasswordForAnonymous');
        await loginPage.clickLoginButton();

        // Verify login succeeded
        await expect(page).not.toHaveURL(/.*\/login/);
        await expect.poll(async () => page.evaluate(() => localStorage.getItem('token'))).not.toBeNull();

        // Step 2: Navigate to home to ensure navbar is visible
        // await page.goto('/');
        // await page.waitForLoadState('networkidle');

        // Step 3: Click on username dropdown to reveal profile option
        await navBar.clickUsernameDropdown();

        // Step 4: Click on profile option
        await navBar.clickProfileOption();

        // Verify navigation to profile page
        // Should match http://localhost:8081/c/46103443b5724e24 pattern since profile page is now under /c/:id
        await expect(page).toHaveURL(/c\/.*/);
    });
});