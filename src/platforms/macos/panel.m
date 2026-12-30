#import <Cocoa/Cocoa.h>
#import <QuartzCore/CAMetalLayer.h>

#include "pet.h"

@interface PetView : NSView <NSApplicationDelegate>
@end
@implementation PetView {
    NSPanel *_panel;
    NSStatusItem *_status;
    NSMenu *_options;
    NSTimer *_timer;
    void *_player;
    NSInteger _choice;
    BOOL _sleeping, _dragging;
    NSPoint _start, _origin;
    id _mouse, _local;
}
- (BOOL)acceptsFirstMouse:(NSEvent *)e { return YES; }
- (void)frameEvent:(int)event {
    [_timer invalidate]; _timer=nil;
    double next=pp_frame(_player,event,_choice);
    if(next>0){
        _timer=[NSTimer scheduledTimerWithTimeInterval:next repeats:NO block:^(NSTimer *timer){ (void)timer;
            [self frameEvent:PP_TICK];
        }];
        if(next>1) _timer.tolerance=0.08;
    }
}
- (void)buildMenu {
    _options=[[NSMenu alloc] initWithTitle:@"Pocket Pals"];
    for (NSInteger n=0;;n++){
        const char *name=pp_name(_player,n);
        if(!name) break;
        NSMenuItem *item=[_options addItemWithTitle:[NSString stringWithUTF8String:name] action:@selector(pick:) keyEquivalent:@""];
        item.tag=n; item.target=self;item.state=(n==_choice?NSControlStateValueOn:NSControlStateValueOff);
    }
    [_options addItem:NSMenuItem.separatorItem];
    [_options addItemWithTitle:(_sleeping?@"Wake up":@"Take a nap") action:@selector(nap:) keyEquivalent:@""].target=self;
    [_options addItemWithTitle:@"Return to corner" action:@selector(home:) keyEquivalent:@""].target=self;
    [_options addItem:NSMenuItem.separatorItem];
    [_options addItemWithTitle:@"Quit Pocket Pals" action:@selector(terminate:) keyEquivalent:@"q"].target=NSApp;
    _status.menu=_options;
}
- (void)pick:(NSMenuItem *)sender {
    _choice=sender.tag;
    [self frameEvent:PP_SELECT];

    [self buildMenu];
}
- (void)nap:(id)sender {
    _sleeping=!_sleeping;
    [self frameEvent:_sleeping?PP_NAP:PP_WAKE];[self buildMenu];
}
- (void)home:(id)sender {
    NSRect area=NSScreen.mainScreen.visibleFrame;
    [_panel setFrameOrigin:NSMakePoint(NSMaxX(area)-NSWidth(self.bounds)-20,NSMinY(area)+2)];
    [self updateMouse];
}
- (void)updateMouse {
    if(_dragging)return;
    NSPoint pt=[_panel convertPointFromScreen:NSEvent.mouseLocation];
    double x=2*pt.x/NSWidth(self.bounds)-1,y=2*pt.y/NSHeight(self.bounds)-1;
    // Compact interaction targets around the face and body. No polling.
    BOOL inside=(x*x/0.43+(y-0.11)*(y-0.11)/0.214<1 || x*x/0.214+(y+0.52)*(y+0.52)/0.124<1);
    if(_panel.ignoresMouseEvents==inside) _panel.ignoresMouseEvents=!inside;
}
- (void)rightMouseDown:(NSEvent *)e { [NSMenu popUpContextMenu:_options withEvent:e forView:self]; }
- (void)mouseDown:(NSEvent *)e {
    _dragging=YES;_start=NSEvent.mouseLocation;_origin=_panel.frame.origin;
}
- (void)mouseDragged:(NSEvent *)e {
    NSPoint p=NSEvent.mouseLocation;
    [_panel setFrameOrigin:NSMakePoint(_origin.x+p.x-_start.x,_origin.y+p.y-_start.y)];
}
- (void)mouseUp:(NSEvent *)e {
    _dragging=NO;
    NSPoint p=NSEvent.mouseLocation;
    if(hypot(p.x-_start.x,p.y-_start.y)<4){
        if(_sleeping){_sleeping=NO;[self buildMenu];}
        [self frameEvent:PP_HOP];
    }
    [self updateMouse];
}
- (void)applicationDidFinishLaunching:(NSNotification *)note {
    _panel=[[NSPanel alloc] initWithContentRect:self.bounds styleMask:NSWindowStyleMaskBorderless|NSWindowStyleMaskNonactivatingPanel backing:NSBackingStoreBuffered defer:NO];
    _panel.backgroundColor=NSColor.clearColor;_panel.opaque=NO;_panel.hasShadow=NO;
    _panel.level=NSFloatingWindowLevel;_panel.hidesOnDeactivate=NO;
    _panel.collectionBehavior=NSWindowCollectionBehaviorCanJoinAllSpaces|NSWindowCollectionBehaviorIgnoresCycle;
    _panel.contentView=self;
    CAMetalLayer *layer=[CAMetalLayer layer];layer.opaque=NO;
    self.layer=layer;self.wantsLayer=YES;
    layer.contentsScale=2;
    [self home:nil];
    _player=pp_start((__bridge void *)layer,(uint32_t)NSWidth(self.bounds)*2);
    if(!_player){
        NSAlert *error=[NSAlert new];error.messageText=@"Pocket Pals couldn’t start Metal.";
        error.informativeText=@"Open the app in a Mac desktop session with a Metal-capable GPU.";
        [error runModal];[NSApp terminate:nil];return;
    }
    _status=[NSStatusBar.systemStatusBar statusItemWithLength:NSSquareStatusItemLength];
    _status.button.image=[NSImage imageWithSystemSymbolName:@"pawprint.fill" accessibilityDescription:@"Pocket Pals"];
    [self buildMenu];
    _mouse=[NSEvent addGlobalMonitorForEventsMatchingMask:NSEventMaskMouseMoved handler:^(NSEvent *e){(void)e;[self updateMouse];}];
    _local=[NSEvent addLocalMonitorForEventsMatchingMask:NSEventMaskMouseMoved handler:^NSEvent *(NSEvent *e){[self updateMouse];return e;}];
    _panel.acceptsMouseMovedEvents=YES;
    [_panel orderFrontRegardless];
    [self frameEvent:PP_TICK];
}
- (void)applicationWillTerminate:(NSNotification *)note {
    [_timer invalidate];
    if(_mouse)[NSEvent removeMonitor:_mouse];
    if(_local)[NSEvent removeMonitor:_local];
    pp_stop(_player);
}
@end

int pp_run(void) {
    @autoreleasepool{
        NSApplication *app=NSApplication.sharedApplication;
        [app setActivationPolicy:NSApplicationActivationPolicyAccessory];
        __attribute__((objc_precise_lifetime)) PetView *v=[[PetView alloc] initWithFrame:NSMakeRect(0,0,184,184)];
        app.delegate=v;
        [app run];
        return 0;
    }
}
