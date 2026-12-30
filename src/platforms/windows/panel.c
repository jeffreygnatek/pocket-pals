#define UNICODE
#define _UNICODE
#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include <windowsx.h>
#include <string.h>
#include "pet.h"

enum { PET_SIZE=192, MENU_PET=100, MENU_SLEEP=1, MENU_CORNER, MENU_QUIT };
static struct {
    void *player;
    int selected;
    BOOL sleeping,dragging,moved;
    POINT down,origin;
    HDC memory;
    HBITMAP bitmap;
    HGDIOBJ original;
    void *data;
} pet;
static void home(HWND window) {
    RECT area;
    SystemParametersInfoW(SPI_GETWORKAREA,0,&area,0);
    SetWindowPos(window,HWND_TOPMOST,area.right-PET_SIZE-20,area.bottom-PET_SIZE-8,PET_SIZE,PET_SIZE,SWP_NOACTIVATE);
}
static void update(HWND window,int event) {
    KillTimer(window,1);
    double delay=pp_frame(pet.player,event,pet.selected);
    memcpy(pet.data,pp_pixels(pet.player),PET_SIZE*PET_SIZE*4);
    SIZE dimensions={PET_SIZE,PET_SIZE};
    POINT src={0,0};
    BLENDFUNCTION alpha={AC_SRC_OVER,0,255,AC_SRC_ALPHA};
    UpdateLayeredWindow(window,NULL,NULL,&dimensions,pet.memory,&src,0,&alpha,ULW_ALPHA);
    if(delay>0) SetTimer(window,1,(UINT)(delay*1000+0.5),NULL);
}
static void popup(HWND window) {
    HMENU menu=CreatePopupMenu();
    for(int i=0;pp_name(pet.player,i);++i){
        WCHAR name[128]={0};
        MultiByteToWideChar(CP_UTF8,0,pp_name(pet.player,i),-1,name,128);
        AppendMenuW(menu,MF_STRING|(pet.selected==i?MF_CHECKED:0),MENU_PET+i,name);
    }
    AppendMenuW(menu,MF_SEPARATOR,0,NULL);
    AppendMenuW(menu,MF_STRING,MENU_SLEEP,pet.sleeping?L"Wake up":L"Take a nap");
    AppendMenuW(menu,MF_STRING,MENU_CORNER,L"Return to corner");
    AppendMenuW(menu,MF_STRING,MENU_QUIT,L"Quit Pocket Pals");
    POINT p; GetCursorPos(&p);
    SetForegroundWindow(window);
    int cmd=TrackPopupMenu(menu,TPM_RETURNCMD|TPM_RIGHTBUTTON,p.x,p.y,0,window,NULL);
    DestroyMenu(menu);
    if(cmd>=MENU_PET){pet.selected=cmd-MENU_PET;update(window,PP_SELECT);}
    else if(cmd==MENU_SLEEP){pet.sleeping=!pet.sleeping;update(window,pet.sleeping?PP_NAP:PP_WAKE);}
    else if(cmd==MENU_CORNER) home(window);
    else if(cmd==MENU_QUIT) DestroyWindow(window);
}
static LRESULT CALLBACK handle(HWND w,UINT msg,WPARAM wp,LPARAM lp) {
    POINT p; RECT rect;
    switch(msg) {
    case WM_TIMER: if(wp==1) update(w,PP_TICK);return 0;
    case WM_RBUTTONUP: popup(w);return 0;
    case WM_LBUTTONDOWN:
        GetCursorPos(&pet.down);GetWindowRect(w,&rect);
        pet.origin.x=rect.left;pet.origin.y=rect.top;
        pet.dragging=TRUE;pet.moved=FALSE;SetCapture(w);return 0;
    case WM_MOUSEMOVE:
        if(pet.dragging){
            GetCursorPos(&p);
            int dx=p.x-pet.down.x,dy=p.y-pet.down.y;
            if(abs(dx)+abs(dy)>4) pet.moved=TRUE;
            if(pet.moved) SetWindowPos(w,NULL,pet.origin.x+dx,pet.origin.y+dy,0,0,SWP_NOACTIVATE|SWP_NOSIZE|SWP_NOZORDER);
        }
        return 0;
    case WM_LBUTTONUP:
        if(pet.dragging){
            ReleaseCapture();pet.dragging=FALSE;
            if(!pet.moved){pet.sleeping=FALSE;update(w,PP_HOP);}
        }
        return 0;
    case WM_CAPTURECHANGED: pet.dragging=FALSE;return 0;
    case WM_DISPLAYCHANGE: home(w);return 0;
    case WM_DESTROY: KillTimer(w,1);PostQuitMessage(0);return 0;
    default: return DefWindowProcW(w,msg,wp,lp);
    }
}
int pp_run(void) {
    SetProcessDPIAware();
    WNDCLASSW wc={0};
    wc.hInstance=GetModuleHandleW(NULL);
    wc.lpfnWndProc=handle;
    wc.hCursor=LoadCursorW(NULL,IDC_ARROW);
    wc.lpszClassName=L"PocketPalsPanel";
    if(!RegisterClassW(&wc)) return 1;
    HWND window=CreateWindowExW(WS_EX_LAYERED|WS_EX_TOPMOST|WS_EX_TOOLWINDOW|WS_EX_NOACTIVATE,
        wc.lpszClassName,L"Pocket Pals",WS_POPUP,0,0,PET_SIZE,PET_SIZE,NULL,NULL,wc.hInstance,NULL);
    if(!window) return 1;
    BITMAPINFO info={0};
    info.bmiHeader.biSize=sizeof(BITMAPINFOHEADER);
    info.bmiHeader.biWidth=PET_SIZE;info.bmiHeader.biHeight=-PET_SIZE;
    info.bmiHeader.biPlanes=1;info.bmiHeader.biBitCount=32;
    pet.memory=CreateCompatibleDC(NULL);
    pet.bitmap=CreateDIBSection(pet.memory,&info,DIB_RGB_COLORS,&pet.data,NULL,0);
    if(!pet.bitmap||!pet.memory) return 1;
    pet.original=SelectObject(pet.memory,pet.bitmap);
    pet.player=pp_start(NULL,PET_SIZE);
    if(!pet.player) return 1;
    home(window);update(window,PP_TICK);ShowWindow(window,SW_SHOWNOACTIVATE);
    MSG msg;
    while(GetMessageW(&msg,NULL,0,0)>0){TranslateMessage(&msg);DispatchMessageW(&msg);}
    SelectObject(pet.memory,pet.original);
    DeleteObject(pet.bitmap);DeleteDC(pet.memory);
    pp_stop(pet.player);
    return 0;
}
