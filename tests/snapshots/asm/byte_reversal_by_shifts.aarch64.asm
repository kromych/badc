
byte_reversal_by_shifts.aarch64:	file format elf64-littleaarch64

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

<staged64>:
               	rev	x0, x0
               	ret

<terms64>:
               	rev	x0, x0
               	ret

<masks32>:
               	rev	w0, w0
               	ret

<shifts32>:
               	rev	w0, w0
               	ret

<signed32>:
               	rev	w0, w0
               	ret

<pair16>:
               	rev	w0, w0
               	lsr	w0, w0, #16
               	ret

<sum16>:
               	rev	w0, w0
               	lsr	w0, w0, #16
               	ret

<halves32>:
               	and	w1, w0, #0xff00ff
               	lsl	x1, x1, #8
               	and	w0, w0, #0xff00ff00
               	orr	x0, x1, x0, lsr #8
               	ret

<rotate64>:
               	ror	x0, x0, #0x8
               	ret

<widened32>:
               	rev	w0, w0
               	sxtw	x0, w0
               	ret

<main>:
               	stp	x20, x21, [sp, #-0x40]!
               	stp	x22, x23, [sp, #0x10]
               	str	x24, [sp, #0x20]
               	stp	x29, x30, [sp, #0x30]
               	add	x29, sp, #0x30
               	mov	x20, #0xcdef            // =52719
               	movk	x20, #0x89ab, lsl #16
               	movk	x20, #0x4567, lsl #32
               	movk	x20, #0x123, lsl #48
               	mov	x21, #0x0               // =0
               	mov	x0, x20
               	bl	<addr>
               	ubfx	x1, x20, #8, #8
               	orr	x1, x1, x20, lsl #8
               	ubfx	x2, x20, #16, #8
               	orr	x1, x2, x1, lsl #8
               	ubfx	x2, x20, #24, #8
               	orr	x24, x2, x1, lsl #8
               	rev	x22, x20
               	cmp	x0, x22
               	b.ne	<addr>
               	mov	x0, x20
               	bl	<addr>
               	cmp	x0, x22
               	b.ne	<addr>
               	mov	x0, x20
               	bl	<addr>
               	rev	w23, w20
               	lsr	w23, w23, #16
               	rev	w22, w20
               	cmp	w0, w22
               	b.ne	<addr>
               	mov	x0, x20
               	bl	<addr>
               	cmp	w0, w22
               	b.ne	<addr>
               	mov	x0, x20
               	bl	<addr>
               	cmp	w0, w22
               	b.ne	<addr>
               	and	x22, x20, #0xffff
               	mov	x0, x22
               	bl	<addr>
               	and	x0, x0, #0xffff
               	cmp	w0, w23
               	b.ne	<addr>
               	mov	x0, x22
               	bl	<addr>
               	and	x0, x0, #0xffff
               	cmp	w0, w23
               	b.ne	<addr>
               	mov	x0, x20
               	bl	<addr>
               	mov	w1, w20
               	rev	w2, w20
               	lsr	w2, w2, #16
               	lsr	x3, x1, #16
               	orr	x2, x2, x3, lsl #24
               	lsr	x1, x1, #24
               	orr	x1, x2, x1, lsl #16
               	cmp	w0, w1
               	b.ne	<addr>
               	mov	x0, x20
               	bl	<addr>
               	ror	x1, x20, #0x8
               	cmp	x0, x1
               	b.ne	<addr>
               	mov	x0, x20
               	bl	<addr>
               	sxtw	x1, w24
               	cmp	x0, x1
               	b.ne	<addr>
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x0, x20, x17
               	mov	x17, #0x814f            // =33103
               	movk	x17, #0xf767, lsl #16
               	movk	x17, #0x7b7e, lsl #32
               	movk	x17, #0x1405, lsl #48
               	add	x0, x0, x17
               	eor	x20, x0, x0, lsr #29
               	add	x21, x21, #0x1
               	cmp	w21, #0x1, lsl #12      // =0x1000
               	b.lt	<addr>
               	mov	x0, #0x0                // =0
               	ldp	x29, x30, [sp, #0x30]
               	ldr	x24, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x40
               	ret
               	mov	x0, #0xa                // =10
               	ldp	x29, x30, [sp, #0x30]
               	ldr	x24, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x40
               	ret
               	mov	x0, #0x9                // =9
               	ldp	x29, x30, [sp, #0x30]
               	ldr	x24, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x40
               	ret
               	mov	x0, #0x8                // =8
               	ldp	x29, x30, [sp, #0x30]
               	ldr	x24, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x40
               	ret
               	mov	x0, #0x7                // =7
               	ldp	x29, x30, [sp, #0x30]
               	ldr	x24, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x40
               	ret
               	mov	x0, #0x6                // =6
               	ldp	x29, x30, [sp, #0x30]
               	ldr	x24, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x40
               	ret
               	mov	x0, #0x5                // =5
               	ldp	x29, x30, [sp, #0x30]
               	ldr	x24, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x40
               	ret
               	mov	x0, #0x4                // =4
               	ldp	x29, x30, [sp, #0x30]
               	ldr	x24, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x40
               	ret
               	mov	x0, #0x3                // =3
               	ldp	x29, x30, [sp, #0x30]
               	ldr	x24, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x40
               	ret
               	mov	x0, #0x2                // =2
               	ldp	x29, x30, [sp, #0x30]
               	ldr	x24, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x40
               	ret
               	mov	x0, #0x1                // =1
               	ldp	x29, x30, [sp, #0x30]
               	ldr	x24, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x40
               	ret
