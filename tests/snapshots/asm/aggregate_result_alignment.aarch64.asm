
aggregate_result_alignment.aarch64:	file format elf64-littleaarch64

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

<probe_vla>:
               	stp	x20, x21, [sp, #-0x70]!
               	str	x22, [sp, #0x10]
               	stp	x29, x30, [sp, #0x60]
               	add	x29, sp, #0x60
               	sxtw	x21, w0
               	add	x17, x21, #0xf
               	and	x17, x17, #0xfffffffffffffff0
               	mov	x22, sp
               	sub	x22, x22, x17
               	lsr	x17, x17, #12
               	cbz	x17, <addr>
               	sub	sp, sp, #0x1, lsl #12   // =0x1000
               	str	xzr, [sp]
               	subs	x17, x17, #0x1
               	b.ne	<addr>
               	mov	sp, x22
               	and	x20, x1, #0xff
               	mov	x0, x22
               	mov	x2, x21
               	mov	x1, x20
               	bl	<addr>
               	sub	x0, x29, #0x40
               	sturb	w20, [x29, #-0x40]
               	sturb	w20, [x29, #-0x3f]
               	sturb	w20, [x29, #-0x3e]
               	sturb	w20, [x29, #-0x3d]
               	sturb	w20, [x29, #-0x3c]
               	sturb	w20, [x29, #-0x3b]
               	sturb	w20, [x29, #-0x3a]
               	sturb	w20, [x29, #-0x39]
               	sturb	w20, [x29, #-0x38]
               	sturb	w20, [x29, #-0x37]
               	sturb	w20, [x29, #-0x36]
               	sturb	w20, [x29, #-0x35]
               	sturb	w20, [x29, #-0x34]
               	sturb	w20, [x29, #-0x33]
               	sturb	w20, [x29, #-0x32]
               	sturb	w20, [x29, #-0x31]
               	sturb	w20, [x29, #-0x30]
               	sturb	w20, [x29, #-0x2f]
               	sturb	w20, [x29, #-0x2e]
               	sturb	w20, [x29, #-0x2d]
               	sturb	w20, [x29, #-0x2c]
               	sturb	w20, [x29, #-0x2b]
               	sturb	w20, [x29, #-0x2a]
               	sturb	w20, [x29, #-0x29]
               	sturb	w20, [x29, #-0x28]
               	sturb	w20, [x29, #-0x27]
               	sturb	w20, [x29, #-0x26]
               	sturb	w20, [x29, #-0x25]
               	sturb	w20, [x29, #-0x24]
               	sturb	w20, [x29, #-0x23]
               	sturb	w20, [x29, #-0x22]
               	sturb	w20, [x29, #-0x21]
               	and	x0, x0, #0xf
               	sub	x1, x29, #0x20
               	sturb	w20, [x29, #-0x20]
               	sturb	w20, [x29, #-0x1f]
               	sturb	w20, [x29, #-0x1e]
               	sturb	w20, [x29, #-0x1d]
               	sturb	w20, [x29, #-0x1c]
               	sturb	w20, [x29, #-0x1b]
               	sturb	w20, [x29, #-0x1a]
               	sturb	w20, [x29, #-0x19]
               	sturb	w20, [x29, #-0x18]
               	sturb	w20, [x29, #-0x17]
               	sturb	w20, [x29, #-0x16]
               	sturb	w20, [x29, #-0x15]
               	sturb	w20, [x29, #-0x14]
               	sturb	w20, [x29, #-0x13]
               	sturb	w20, [x29, #-0x12]
               	sturb	w20, [x29, #-0x11]
               	and	x1, x1, #0xf
               	add	x0, x0, x1
               	sub	x1, x21, #0x1
               	ldrb	w1, [x22, w1, sxtw]
               	add	x0, x0, x1
               	sub	x0, x0, x20
               	sub	sp, x29, #0x60
               	ldp	x29, x30, [sp, #0x60]
               	ldr	x22, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x70
               	ret

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x50
               	str	x20, [sp]
               	sub	sp, sp, #0x80
               	mov	x16, sp
               	and	sp, x16, #0xffffffffffffffe0
               	add	x0, sp, #0x40
               	mov	x1, #0x101010101010101  // =72340172838076673
               	str	x1, [sp, #0x40]
               	str	x1, [sp, #0x48]
               	str	x1, [sp, #0x50]
               	str	x1, [sp, #0x58]
               	and	x0, x0, #0xf
               	add	x1, sp, #0x60
               	mov	x2, #0x101010101010101  // =72340172838076673
               	str	x2, [sp, #0x60]
               	str	x2, [sp, #0x68]
               	and	x1, x1, #0xf
               	add	x20, x0, x1
               	mov	x0, sp
               	mov	x1, #0x1                // =1
               	mov	x2, #0x40               // =64
               	bl	<addr>
               	mov	x0, sp
               	and	x0, x0, #0x1f
               	add	x0, x20, x0
               	cbz	x0, <addr>
               	add	x0, x0, #0x3e8
               	cbz	w0, <addr>
               	mov	x0, #0x1                // =1
               	sub	sp, x29, #0x50
               	ldr	x20, [sp]
               	mov	sp, x29
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, #0x2                // =2
               	stur	x1, [x29, #-0x30]
               	add	x0, sp, #0x40
               	mov	x2, #0x202020202020202  // =144680345676153346
               	str	x2, [sp, #0x40]
               	str	x2, [sp, #0x48]
               	str	x2, [sp, #0x50]
               	str	x2, [sp, #0x58]
               	and	x0, x0, #0xf
               	add	x2, sp, #0x60
               	mov	x3, #0x202020202020202  // =144680345676153346
               	str	x3, [sp, #0x60]
               	str	x3, [sp, #0x68]
               	and	x2, x2, #0xf
               	add	x20, x0, x2
               	mov	x0, sp
               	mov	x2, #0x40               // =64
               	bl	<addr>
               	mov	x0, sp
               	and	x0, x0, #0x1f
               	add	x0, x20, x0
               	cbz	x0, <addr>
               	add	x0, x0, #0x3e8
               	ldur	x1, [x29, #-0x30]
               	sub	x1, x1, #0x2
               	add	x0, x0, x1
               	mov	x1, sp
               	mov	x2, #0x202020202020202  // =144680345676153346
               	str	x2, [sp]
               	str	x2, [sp, #0x8]
               	str	x2, [sp, #0x10]
               	str	x2, [sp, #0x18]
               	and	x1, x1, #0xf
               	add	x0, x0, x1
               	add	x1, sp, #0x40
               	str	x2, [sp, #0x40]
               	str	x2, [sp, #0x48]
               	and	x1, x1, #0xf
               	add	x0, x0, x1
               	cbz	w0, <addr>
               	mov	x0, #0x2                // =2
               	sub	sp, x29, #0x50
               	ldr	x20, [sp]
               	mov	sp, x29
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, #0x3                // =3
               	stur	x1, [x29, #-0x10]
               	stur	x1, [x29, #-0x8]
               	mov	x2, sp
               	mov	x0, #0x303030303030303  // =217020518514230019
               	stp	x0, x0, [sp]
               	stp	x0, x0, [sp, #0x10]
               	stp	x0, x0, [sp, #0x20]
               	stp	x0, x0, [sp, #0x30]
               	and	x20, x2, #0x1f
               	add	x0, sp, #0x40
               	mov	x2, #0x303030303030303  // =217020518514230019
               	str	x2, [sp, #0x40]
               	str	x2, [sp, #0x48]
               	str	x2, [sp, #0x50]
               	str	x2, [sp, #0x58]
               	and	x0, x0, #0xf
               	add	x2, sp, #0x60
               	mov	x3, #0x303030303030303  // =217020518514230019
               	str	x3, [sp, #0x60]
               	str	x3, [sp, #0x68]
               	and	x2, x2, #0xf
               	add	x16, x0, x2
               	stur	x16, [x29, #-0x38]
               	mov	x0, sp
               	mov	x2, #0x40               // =64
               	bl	<addr>
               	mov	x0, sp
               	and	x0, x0, #0x1f
               	ldur	x16, [x29, #-0x38]
               	add	x0, x16, x0
               	cbz	x0, <addr>
               	add	x0, x0, #0x3e8
               	ldur	x1, [x29, #-0x10]
               	ldur	x2, [x29, #-0x8]
               	sub	x1, x1, x2
               	add	x0, x0, x1
               	add	x1, sp, #0x40
               	mov	x2, #0x303030303030303  // =217020518514230019
               	str	x2, [sp, #0x40]
               	str	x2, [sp, #0x48]
               	str	x2, [sp, #0x50]
               	str	x2, [sp, #0x58]
               	and	x1, x1, #0xf
               	add	x0, x0, x1
               	add	x1, sp, #0x60
               	str	x2, [sp, #0x60]
               	str	x2, [sp, #0x68]
               	and	x1, x1, #0xf
               	add	x1, x0, x1
               	mov	x2, sp
               	mov	x0, #0x303030303030303  // =217020518514230019
               	stp	x0, x0, [sp]
               	stp	x0, x0, [sp, #0x10]
               	stp	x0, x0, [sp, #0x20]
               	stp	x0, x0, [sp, #0x30]
               	and	x0, x2, #0x1f
               	add	x0, x1, x0
               	mov	x1, #0x64               // =100
               	madd	x0, x20, x1, x0
               	add	x0, x0, #0x3
               	subs	w0, w0, #0x3
               	b.eq	<addr>
               	mov	x0, #0x3                // =3
               	sub	sp, x29, #0x50
               	ldr	x20, [sp]
               	mov	sp, x29
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, #0x4                // =4
               	stur	x1, [x29, #-0x28]
               	stur	x1, [x29, #-0x20]
               	stur	x1, [x29, #-0x18]
               	ldur	x0, [x29, #-0x28]
               	ldur	x2, [x29, #-0x20]
               	add	x0, x0, x2
               	ldur	x2, [x29, #-0x18]
               	sub	x0, x0, x2, lsl #1
               	add	x2, sp, #0x40
               	mov	x3, #0x404040404040404  // =289360691352306692
               	str	x3, [sp, #0x40]
               	str	x3, [sp, #0x48]
               	str	x3, [sp, #0x50]
               	str	x3, [sp, #0x58]
               	and	x2, x2, #0xf
               	add	x0, x0, x2
               	add	x2, sp, #0x60
               	str	x3, [sp, #0x60]
               	str	x3, [sp, #0x68]
               	and	x2, x2, #0xf
               	add	x2, x0, x2
               	mov	x3, sp
               	mov	x0, #0x404040404040404  // =289360691352306692
               	stp	x0, x0, [sp]
               	stp	x0, x0, [sp, #0x10]
               	stp	x0, x0, [sp, #0x20]
               	stp	x0, x0, [sp, #0x30]
               	and	x0, x3, #0x1f
               	add	x0, x2, x0
               	cbz	w0, <addr>
               	mov	x0, x1
               	sub	sp, x29, #0x50
               	ldr	x20, [sp]
               	mov	sp, x29
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x5                // =5
               	mov	x1, #0x5                // =5
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, #0x5                // =5
               	sub	sp, x29, #0x50
               	ldr	x20, [sp]
               	mov	sp, x29
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x6                // =6
               	mov	x1, #0x6                // =6
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, #0x6                // =6
               	sub	sp, x29, #0x50
               	ldr	x20, [sp]
               	mov	sp, x29
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	sub	sp, x29, #0x50
               	ldr	x20, [sp]
               	mov	sp, x29
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, sp
               	mov	x1, #0x3                // =3
               	mov	x2, #0x40               // =64
               	bl	<addr>
               	ldrb	w0, [sp, #0x3f]
               	add	x0, x0, #0x6
               	sub	x0, x0, #0x9
               	b	<addr>
               	mov	x0, sp
               	mov	x1, #0x2                // =2
               	mov	x2, #0x40               // =64
               	bl	<addr>
               	ldrb	w0, [sp, #0x3f]
               	add	x0, x0, #0x4
               	sub	x0, x0, #0x6
               	b	<addr>
               	mov	x0, sp
               	mov	x1, #0x1                // =1
               	mov	x2, #0x40               // =64
               	bl	<addr>
               	ldrb	w0, [sp, #0x3f]
               	add	x0, x0, #0x2
               	sub	x0, x0, #0x3
               	b	<addr>
