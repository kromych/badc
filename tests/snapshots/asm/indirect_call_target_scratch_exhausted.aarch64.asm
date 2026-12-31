
indirect_call_target_scratch_exhausted.aarch64:	file format elf64-littleaarch64

Disassembly of section .text:

<_start>:
               	mov	x29, #0x0               // =0
               	add	x2, x0, #0x0
               	mov	x0, sp
               	mov	x1, <entry_off>
               	movk	x1, #0x0, lsl #16
               	b	<addr>
               	brk	#0x1
               	brk	#0x1

<sum16p>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0xc0
               	mov	x16, sp
               	ldr	x17, [x29, #0x10]
               	str	x17, [x16]
               	ldr	x17, [x29, #0x18]
               	str	x17, [x16, #0x8]
               	add	x16, sp, #0x10
               	ldr	x17, [x29, #0x20]
               	str	x17, [x16]
               	ldr	x17, [x29, #0x28]
               	str	x17, [x16, #0x8]
               	add	x16, sp, #0x20
               	ldr	x17, [x29, #0x30]
               	str	x17, [x16]
               	ldr	x17, [x29, #0x38]
               	str	x17, [x16, #0x8]
               	add	x16, sp, #0x30
               	ldr	x17, [x29, #0x40]
               	str	x17, [x16]
               	ldr	x17, [x29, #0x48]
               	str	x17, [x16, #0x8]
               	add	x16, sp, #0x40
               	ldr	x17, [x29, #0x50]
               	str	x17, [x16]
               	ldr	x17, [x29, #0x58]
               	str	x17, [x16, #0x8]
               	add	x16, sp, #0x50
               	ldr	x17, [x29, #0x60]
               	str	x17, [x16]
               	ldr	x17, [x29, #0x68]
               	str	x17, [x16, #0x8]
               	add	x16, sp, #0x60
               	ldr	x17, [x29, #0x70]
               	str	x17, [x16]
               	ldr	x17, [x29, #0x78]
               	str	x17, [x16, #0x8]
               	add	x16, sp, #0x70
               	ldr	x17, [x29, #0x80]
               	str	x17, [x16]
               	ldr	x17, [x29, #0x88]
               	str	x17, [x16, #0x8]
               	add	x16, sp, #0x80
               	ldr	x17, [x29, #0x90]
               	str	x17, [x16]
               	ldr	x17, [x29, #0x98]
               	str	x17, [x16, #0x8]
               	add	x16, sp, #0x90
               	ldr	x17, [x29, #0xa0]
               	str	x17, [x16]
               	ldr	x17, [x29, #0xa8]
               	str	x17, [x16, #0x8]
               	add	x16, sp, #0xa0
               	ldr	x17, [x29, #0xb0]
               	str	x17, [x16]
               	ldr	x17, [x29, #0xb8]
               	str	x17, [x16, #0x8]
               	add	x16, sp, #0xb0
               	ldr	x17, [x29, #0xc0]
               	str	x17, [x16]
               	ldr	x17, [x29, #0xc8]
               	str	x17, [x16, #0x8]
               	add	x0, x0, x1
               	add	x0, x0, x2
               	add	x0, x0, x3
               	add	x0, x0, x4
               	add	x0, x0, x5
               	add	x0, x0, x6
               	add	x0, x0, x7
               	ldr	x1, [sp]
               	add	x0, x0, x1
               	ldr	x1, [sp, #0x8]
               	add	x0, x0, x1
               	ldr	x1, [sp, #0x10]
               	add	x0, x0, x1
               	ldr	x1, [sp, #0x18]
               	add	x0, x0, x1
               	ldr	x1, [sp, #0x20]
               	add	x0, x0, x1
               	ldr	x1, [sp, #0x28]
               	add	x0, x0, x1
               	ldr	x1, [sp, #0x30]
               	add	x0, x0, x1
               	ldr	x1, [sp, #0x38]
               	add	x0, x0, x1
               	ldr	x1, [sp, #0x40]
               	add	x0, x0, x1
               	ldr	x1, [sp, #0x48]
               	add	x0, x0, x1
               	ldr	x1, [sp, #0x50]
               	add	x0, x0, x1
               	ldr	x1, [sp, #0x58]
               	add	x0, x0, x1
               	ldr	x1, [sp, #0x60]
               	add	x0, x0, x1
               	ldr	x1, [sp, #0x68]
               	add	x0, x0, x1
               	ldr	x1, [sp, #0x70]
               	add	x0, x0, x1
               	ldr	x1, [sp, #0x78]
               	add	x0, x0, x1
               	ldr	x1, [sp, #0x80]
               	add	x0, x0, x1
               	ldr	x1, [sp, #0x88]
               	add	x0, x0, x1
               	ldr	x1, [sp, #0x90]
               	add	x0, x0, x1
               	ldr	x1, [sp, #0x98]
               	add	x0, x0, x1
               	ldr	x1, [sp, #0xa0]
               	add	x0, x0, x1
               	ldr	x1, [sp, #0xa8]
               	add	x0, x0, x1
               	ldr	x1, [sp, #0xb0]
               	add	x0, x0, x1
               	ldr	x1, [sp, #0xb8]
               	add	x0, x0, x1
               	add	sp, sp, #0xc0
               	ldp	x29, x30, [sp], #0x10
               	ret

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0xd0
               	stp	x20, x21, [sp, #0xc0]
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	stp	x0, x0, [x1]
               	mov	x2, #0x1                // =1
               	mov	x3, #0x2                // =2
               	stp	x2, x3, [x1, #0x10]
               	mov	x5, #0x4                // =4
               	stp	x3, x5, [x1, #0x20]
               	mov	x6, #0x3                // =3
               	mov	x7, #0x6                // =6
               	stp	x6, x7, [x1, #0x30]
               	mov	x4, #0x8                // =8
               	stp	x5, x4, [x1, #0x40]
               	mov	x9, #0x5                // =5
               	mov	x8, #0xa                // =10
               	stp	x9, x8, [x1, #0x50]
               	mov	x9, #0xc                // =12
               	stp	x7, x9, [x1, #0x60]
               	mov	x11, #0x7               // =7
               	mov	x10, #0xe               // =14
               	stp	x11, x10, [x1, #0x70]
               	mov	x11, #0x10              // =16
               	stp	x4, x11, [x1, #0x80]
               	mov	x4, #0x9                // =9
               	mov	x11, #0x12              // =18
               	stp	x4, x11, [x1, #0x90]
               	mov	x4, #0x14               // =20
               	stp	x8, x4, [x1, #0xa0]
               	mov	x4, #0xb                // =11
               	mov	x8, #0x16               // =22
               	stp	x4, x8, [x1, #0xb0]
               	mov	x4, #0x18               // =24
               	stp	x9, x4, [x1, #0xc0]
               	mov	x4, #0xd                // =13
               	mov	x8, #0x1a               // =26
               	stp	x4, x8, [x1, #0xd0]
               	mov	x4, #0x1c               // =28
               	stp	x10, x4, [x1, #0xe0]
               	mov	x4, #0xf                // =15
               	mov	x8, #0x1e               // =30
               	stp	x4, x8, [x1, #0xf0]
               	add	x4, x1, #0x40
               	add	x8, x1, #0x50
               	add	x9, x1, #0x60
               	add	x10, x1, #0x70
               	add	x11, x1, #0x80
               	add	x12, x1, #0x90
               	add	x13, x1, #0xa0
               	add	x14, x1, #0xb0
               	add	x15, x1, #0xc0
               	add	x20, x1, #0xd0
               	add	x21, x1, #0xe0
               	add	x1, x1, #0xf0
               	mov	x16, x4
               	ldr	x17, [x16]
               	str	x17, [sp]
               	ldr	x17, [x16, #0x8]
               	str	x17, [sp, #0x8]
               	mov	x16, x8
               	ldr	x17, [x16]
               	str	x17, [sp, #0x10]
               	ldr	x17, [x16, #0x8]
               	str	x17, [sp, #0x18]
               	mov	x16, x9
               	ldr	x17, [x16]
               	str	x17, [sp, #0x20]
               	ldr	x17, [x16, #0x8]
               	str	x17, [sp, #0x28]
               	mov	x16, x10
               	ldr	x17, [x16]
               	str	x17, [sp, #0x30]
               	ldr	x17, [x16, #0x8]
               	str	x17, [sp, #0x38]
               	mov	x16, x11
               	ldr	x17, [x16]
               	str	x17, [sp, #0x40]
               	ldr	x17, [x16, #0x8]
               	str	x17, [sp, #0x48]
               	mov	x16, x12
               	ldr	x17, [x16]
               	str	x17, [sp, #0x50]
               	ldr	x17, [x16, #0x8]
               	str	x17, [sp, #0x58]
               	mov	x16, x13
               	ldr	x17, [x16]
               	str	x17, [sp, #0x60]
               	ldr	x17, [x16, #0x8]
               	str	x17, [sp, #0x68]
               	mov	x16, x14
               	ldr	x17, [x16]
               	str	x17, [sp, #0x70]
               	ldr	x17, [x16, #0x8]
               	str	x17, [sp, #0x78]
               	mov	x16, x15
               	ldr	x17, [x16]
               	str	x17, [sp, #0x80]
               	ldr	x17, [x16, #0x8]
               	str	x17, [sp, #0x88]
               	mov	x16, x20
               	ldr	x17, [x16]
               	str	x17, [sp, #0x90]
               	ldr	x17, [x16, #0x8]
               	str	x17, [sp, #0x98]
               	mov	x16, x21
               	ldr	x17, [x16]
               	str	x17, [sp, #0xa0]
               	ldr	x17, [x16, #0x8]
               	str	x17, [sp, #0xa8]
               	mov	x16, x1
               	ldr	x17, [x16]
               	str	x17, [sp, #0xb0]
               	ldr	x17, [x16, #0x8]
               	str	x17, [sp, #0xb8]
               	mov	x1, x0
               	mov	x4, x3
               	bl	<addr>
               	cmp	x0, #0x168
               	b.eq	<addr>
               	mov	x0, #0x2                // =2
               	ldp	x20, x21, [sp, #0xc0]
               	add	sp, sp, #0xd0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	ldp	x20, x21, [sp, #0xc0]
               	add	sp, sp, #0xd0
               	ldp	x29, x30, [sp], #0x10
               	ret
