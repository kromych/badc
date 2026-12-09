
ipa_const_param_guard.aarch64:	file format elf64-littleaarch64

Disassembly of section .text:

<_start>:
               	mov	x29, #0x0               // =0
               	mov	x0, sp
               	mov	x1, <entry_off>
               	movk	x1, #0x0, lsl #16
               	b	<addr>
               	brk	#0x1
               	brk	#0x1
               	brk	#0x1

<patch_map>:
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldr	x2, [x1]
               	ldr	x3, [x1, #0x8]
               	add	x2, x2, x3, lsl #1
               	ldr	x3, [x1, #0x10]
               	add	x3, x3, x3, lsl #1
               	add	x2, x2, x3
               	ldr	x3, [x1, #0x18]
               	add	x2, x2, x3, lsl #2
               	ldr	x3, [x1, #0x20]
               	add	x3, x3, x3, lsl #2
               	add	x2, x2, x3
               	ldr	x3, [x1, #0x28]
               	mov	x4, #0x6                // =6
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x30]
               	mov	x4, #0x7                // =7
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x38]
               	add	x2, x2, x3, lsl #3
               	ldr	x3, [x1, #0x40]
               	add	x3, x3, x3, lsl #3
               	add	x2, x2, x3
               	ldr	x3, [x1, #0x48]
               	mov	x4, #0xa                // =10
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x50]
               	mov	x4, #0xb                // =11
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x58]
               	mov	x4, #0xc                // =12
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x60]
               	mov	x4, #0xd                // =13
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x68]
               	mov	x4, #0xe                // =14
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x70]
               	mov	x4, #0xf                // =15
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x78]
               	add	x2, x2, x3, lsl #4
               	ldr	x3, [x1, #0x80]
               	add	x3, x3, x3, lsl #4
               	add	x2, x2, x3
               	ldr	x3, [x1, #0x88]
               	mov	x4, #0x12               // =18
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x90]
               	mov	x4, #0x13               // =19
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x98]
               	mov	x4, #0x14               // =20
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0xa0]
               	mov	x4, #0x15               // =21
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0xa8]
               	mov	x4, #0x16               // =22
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0xb0]
               	mov	x4, #0x17               // =23
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0xb8]
               	mov	x4, #0x18               // =24
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0xc0]
               	mov	x4, #0x19               // =25
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0xc8]
               	mov	x4, #0x1a               // =26
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0xd0]
               	mov	x4, #0x1b               // =27
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0xd8]
               	mov	x4, #0x1c               // =28
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0xe0]
               	mov	x4, #0x1d               // =29
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0xe8]
               	mov	x4, #0x1e               // =30
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0xf0]
               	mov	x4, #0x1f               // =31
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0xf8]
               	add	x2, x2, x3, lsl #5
               	ldr	x3, [x1, #0x100]
               	add	x3, x3, x3, lsl #5
               	add	x2, x2, x3
               	ldr	x3, [x1, #0x108]
               	mov	x4, #0x22               // =34
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x110]
               	mov	x4, #0x23               // =35
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x118]
               	mov	x4, #0x24               // =36
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x120]
               	mov	x4, #0x25               // =37
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x128]
               	mov	x4, #0x26               // =38
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x130]
               	mov	x4, #0x27               // =39
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x138]
               	mov	x4, #0x28               // =40
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x140]
               	mov	x4, #0x29               // =41
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x148]
               	mov	x4, #0x2a               // =42
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x150]
               	mov	x4, #0x2b               // =43
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x158]
               	mov	x4, #0x2c               // =44
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x160]
               	mov	x4, #0x2d               // =45
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x168]
               	mov	x4, #0x2e               // =46
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x170]
               	mov	x4, #0x2f               // =47
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x178]
               	mov	x4, #0x30               // =48
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x180]
               	mov	x4, #0x31               // =49
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x188]
               	mov	x4, #0x32               // =50
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x190]
               	mov	x4, #0x33               // =51
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x198]
               	mov	x4, #0x34               // =52
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x1a0]
               	mov	x4, #0x35               // =53
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x1a8]
               	mov	x4, #0x36               // =54
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x1b0]
               	mov	x4, #0x37               // =55
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x1b8]
               	mov	x4, #0x38               // =56
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x1c0]
               	mov	x4, #0x39               // =57
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x1c8]
               	mov	x4, #0x3a               // =58
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x1d0]
               	mov	x4, #0x3b               // =59
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x1d8]
               	mov	x4, #0x3c               // =60
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x1e0]
               	mov	x4, #0x3d               // =61
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x1e8]
               	mov	x4, #0x3e               // =62
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x1f0]
               	mov	x4, #0x3f               // =63
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x1f8]
               	add	x2, x2, x3, lsl #6
               	ldr	x3, [x1, #0x200]
               	add	x3, x3, x3, lsl #6
               	add	x2, x2, x3
               	ldr	x3, [x1, #0x208]
               	mov	x4, #0x42               // =66
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x210]
               	mov	x4, #0x43               // =67
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x218]
               	mov	x4, #0x44               // =68
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x220]
               	mov	x4, #0x45               // =69
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x228]
               	mov	x4, #0x46               // =70
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x230]
               	mov	x4, #0x47               // =71
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x238]
               	mov	x4, #0x48               // =72
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x240]
               	mov	x4, #0x49               // =73
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x248]
               	mov	x4, #0x4a               // =74
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x250]
               	mov	x4, #0x4b               // =75
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x258]
               	mov	x4, #0x4c               // =76
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x260]
               	mov	x4, #0x4d               // =77
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x268]
               	mov	x4, #0x4e               // =78
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x270]
               	mov	x4, #0x4f               // =79
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x278]
               	mov	x4, #0x50               // =80
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x280]
               	mov	x4, #0x51               // =81
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x288]
               	mov	x4, #0x52               // =82
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x290]
               	mov	x4, #0x53               // =83
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x298]
               	mov	x4, #0x54               // =84
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x2a0]
               	mov	x4, #0x55               // =85
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x2a8]
               	mov	x4, #0x56               // =86
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x2b0]
               	mov	x4, #0x57               // =87
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x2b8]
               	mov	x4, #0x58               // =88
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x2c0]
               	mov	x4, #0x59               // =89
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x2c8]
               	mov	x4, #0x5a               // =90
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x2d0]
               	mov	x4, #0x5b               // =91
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x2d8]
               	mov	x4, #0x5c               // =92
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x2e0]
               	mov	x4, #0x5d               // =93
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x2e8]
               	mov	x4, #0x5e               // =94
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x2f0]
               	mov	x4, #0x5f               // =95
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x2f8]
               	mov	x4, #0x60               // =96
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x300]
               	mov	x4, #0x61               // =97
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x308]
               	mov	x4, #0x62               // =98
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x310]
               	mov	x4, #0x63               // =99
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x318]
               	mov	x4, #0x64               // =100
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x320]
               	mov	x4, #0x65               // =101
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x328]
               	mov	x4, #0x66               // =102
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x330]
               	mov	x4, #0x67               // =103
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x338]
               	mov	x4, #0x68               // =104
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x340]
               	mov	x4, #0x69               // =105
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x348]
               	mov	x4, #0x6a               // =106
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x350]
               	mov	x4, #0x6b               // =107
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x358]
               	mov	x4, #0x6c               // =108
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x360]
               	mov	x4, #0x6d               // =109
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x368]
               	mov	x4, #0x6e               // =110
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x370]
               	mov	x4, #0x6f               // =111
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x378]
               	mov	x4, #0x70               // =112
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x380]
               	mov	x4, #0x71               // =113
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x388]
               	mov	x4, #0x72               // =114
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x390]
               	mov	x4, #0x73               // =115
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x398]
               	mov	x4, #0x74               // =116
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x3a0]
               	mov	x4, #0x75               // =117
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x3a8]
               	mov	x4, #0x76               // =118
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x3b0]
               	mov	x4, #0x77               // =119
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x3b8]
               	mov	x4, #0x78               // =120
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x3c0]
               	mov	x4, #0x79               // =121
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x3c8]
               	mov	x4, #0x7a               // =122
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x3d0]
               	mov	x4, #0x7b               // =123
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x3d8]
               	mov	x4, #0x7c               // =124
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x3e0]
               	mov	x4, #0x7d               // =125
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x3e8]
               	mov	x4, #0x7e               // =126
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x3f0]
               	mov	x4, #0x7f               // =127
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x3f8]
               	add	x2, x2, x3, lsl #7
               	ldr	x3, [x1, #0x400]
               	add	x3, x3, x3, lsl #7
               	add	x2, x2, x3
               	ldr	x3, [x1, #0x408]
               	mov	x4, #0x82               // =130
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x410]
               	mov	x4, #0x83               // =131
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x418]
               	mov	x4, #0x84               // =132
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x420]
               	mov	x4, #0x85               // =133
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x428]
               	mov	x4, #0x86               // =134
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x430]
               	mov	x4, #0x87               // =135
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x438]
               	mov	x4, #0x88               // =136
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x440]
               	mov	x4, #0x89               // =137
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x448]
               	mov	x4, #0x8a               // =138
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x450]
               	mov	x4, #0x8b               // =139
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x458]
               	mov	x4, #0x8c               // =140
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x460]
               	mov	x4, #0x8d               // =141
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x468]
               	mov	x4, #0x8e               // =142
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x470]
               	mov	x4, #0x8f               // =143
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x478]
               	mov	x4, #0x90               // =144
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x480]
               	mov	x4, #0x91               // =145
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x488]
               	mov	x4, #0x92               // =146
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x490]
               	mov	x4, #0x93               // =147
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x498]
               	mov	x4, #0x94               // =148
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x4a0]
               	mov	x4, #0x95               // =149
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x4a8]
               	mov	x4, #0x96               // =150
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x4b0]
               	mov	x4, #0x97               // =151
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x4b8]
               	mov	x4, #0x98               // =152
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x4c0]
               	mov	x4, #0x99               // =153
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x4c8]
               	mov	x4, #0x9a               // =154
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x4d0]
               	mov	x4, #0x9b               // =155
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x4d8]
               	mov	x4, #0x9c               // =156
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x4e0]
               	mov	x4, #0x9d               // =157
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x4e8]
               	mov	x4, #0x9e               // =158
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x4f0]
               	mov	x4, #0x9f               // =159
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x4f8]
               	mov	x4, #0xa0               // =160
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x500]
               	mov	x4, #0xa1               // =161
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x508]
               	mov	x4, #0xa2               // =162
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x510]
               	mov	x4, #0xa3               // =163
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x518]
               	mov	x4, #0xa4               // =164
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x520]
               	mov	x4, #0xa5               // =165
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x528]
               	mov	x4, #0xa6               // =166
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x530]
               	mov	x4, #0xa7               // =167
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x538]
               	mov	x4, #0xa8               // =168
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x540]
               	mov	x4, #0xa9               // =169
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x548]
               	mov	x4, #0xaa               // =170
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x550]
               	mov	x4, #0xab               // =171
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x558]
               	mov	x4, #0xac               // =172
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x560]
               	mov	x4, #0xad               // =173
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x568]
               	mov	x4, #0xae               // =174
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x570]
               	mov	x4, #0xaf               // =175
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x578]
               	mov	x4, #0xb0               // =176
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x580]
               	mov	x4, #0xb1               // =177
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x588]
               	mov	x4, #0xb2               // =178
               	madd	x2, x3, x4, x2
               	ldr	x3, [x1, #0x590]
               	mov	x4, #0xb3               // =179
               	madd	x2, x3, x4, x2
               	ldr	x1, [x1, #0x598]
               	mov	x3, #0xb4               // =180
               	madd	x1, x1, x3, x2
               	add	x0, x1, x0
               	add	x0, x0, #0x3
               	ret

<map_a>:
               	mov	x1, #0x3                // =3
               	b	<addr>

<map_b>:
               	mov	x1, #0x3                // =3
               	b	<addr>

<main>:
               	str	x20, [sp, #-0x20]!
               	stp	x29, x30, [sp, #0x10]
               	add	x29, sp, #0x10
               	mov	x1, #0x0                // =0
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	mov	x0, x1
               	str	x0, [x2, x0, lsl #3]
               	add	x3, x0, #0x1
               	str	x3, [x2, x3, lsl #3]
               	add	x3, x0, #0x2
               	str	x3, [x2, x3, lsl #3]
               	add	x3, x0, #0x3
               	str	x3, [x2, x3, lsl #3]
               	add	x0, x0, #0x4
               	cmp	w0, #0xb4
               	b.lt	<addr>
               	mov	x0, #0x0                // =0
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	ldr	x4, [x2, x0, lsl #3]
               	add	x3, x0, #0x1
               	madd	x4, x4, x3, x1
               	ldr	x3, [x2, x3, lsl #3]
               	add	x1, x0, #0x2
               	madd	x3, x3, x1, x4
               	ldr	x4, [x2, x1, lsl #3]
               	add	x1, x0, #0x3
               	madd	x3, x4, x1, x3
               	ldr	x1, [x2, x1, lsl #3]
               	add	x0, x0, #0x4
               	madd	x1, x1, x0, x3
               	cmp	w0, #0xb4
               	b.lt	<addr>
               	add	x20, x1, #0xa
               	mov	x0, #0x7                // =7
               	mov	x1, #0x3                // =3
               	bl	<addr>
               	cmp	x0, x20
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x29, x30, [sp, #0x10]
               	ldr	x20, [sp], #0x20
               	ret
               	mov	x0, #0x7                // =7
               	mov	x1, #0x3                // =3
               	bl	<addr>
               	cmp	x0, x20
               	b.eq	<addr>
               	mov	x0, #0x2                // =2
               	ldp	x29, x30, [sp, #0x10]
               	ldr	x20, [sp], #0x20
               	ret
               	mov	x0, #0x0                // =0
               	ldp	x29, x30, [sp, #0x10]
               	ldr	x20, [sp], #0x20
               	ret
