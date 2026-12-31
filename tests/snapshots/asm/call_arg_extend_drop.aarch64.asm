
call_arg_extend_drop.aarch64:	file format elf64-littleaarch64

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

<fib>:
               	cmp	w0, #0x2
               	b.lt	<addr>
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	sub	x1, x0, #0x1
               	cmp	w1, #0x2
               	b.ge	<addr>
               	sub	x0, x0, #0x2
               	str	x1, [sp, #0x8]
               	bl	<addr>
               	ldr	x1, [sp, #0x8]
               	add	x0, x1, x0
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	sub	x2, x1, #0x1
               	cmp	w2, #0x2
               	b.ge	<addr>
               	sub	x0, x1, #0x2
               	str	x2, [sp, #0x8]
               	bl	<addr>
               	ldr	x2, [sp, #0x8]
               	add	x0, x2, x0
               	add	x0, x0, x2
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	sub	x1, x2, #0x1
               	cmp	w1, #0x2
               	b.ge	<addr>
               	sub	x0, x2, #0x2
               	str	x1, [sp, #0x8]
               	bl	<addr>
               	ldr	x1, [sp, #0x8]
               	add	x0, x1, x0
               	add	x1, x0, x1
               	add	x0, x1, x0
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	sub	x2, x1, #0x1
               	cmp	w2, #0x2
               	b.ge	<addr>
               	sub	x0, x1, #0x2
               	str	x2, [sp, #0x8]
               	bl	<addr>
               	ldr	x2, [sp, #0x8]
               	add	x0, x2, x0
               	add	x1, x0, x2
               	add	x0, x1, x0
               	add	x0, x0, x1
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	sub	x1, x2, #0x1
               	cmp	w1, #0x2
               	b.ge	<addr>
               	sub	x0, x2, #0x2
               	str	x1, [sp, #0x8]
               	bl	<addr>
               	ldr	x1, [sp, #0x8]
               	add	x0, x1, x0
               	add	x1, x0, x1
               	add	x0, x1, x0
               	add	x1, x0, x1
               	add	x0, x1, x0
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	sub	x0, x1, #0x1
               	str	x1, [sp, #0x8]
               	bl	<addr>
               	mov	x2, x0
               	ldr	x1, [sp, #0x8]
               	sub	x0, x1, #0x2
               	str	x2, [sp, #0x8]
               	bl	<addr>
               	ldr	x2, [sp, #0x8]
               	add	x0, x2, x0
               	add	x1, x0, x2
               	add	x0, x1, x0
               	add	x1, x0, x1
               	add	x0, x1, x0
               	add	x0, x0, x1
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ret

<main>:
               	str	x20, [sp, #-0x30]!
               	stp	x29, x30, [sp, #0x20]
               	add	x29, sp, #0x20
               	mov	x0, #0x5                // =5
               	movk	x0, #0xffff, lsl #32
               	movk	x0, #0x7fff, lsl #48
               	str	x0, [sp, #0x18]
               	ldr	x20, [sp, #0x18]
               	sub	x0, x20, #0x1
               	add	x1, x20, #0x1
               	add	x0, x0, x1
               	cmp	w0, #0xa
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x29, x30, [sp, #0x20]
               	ldr	x20, [sp], #0x30
               	ret
               	add	x0, x20, #0xf
               	bl	<addr>
               	mov	x17, #0x1a6d            // =6765
               	cmp	w0, w17
               	b.eq	<addr>
               	mov	x0, #0x2                // =2
               	ldp	x29, x30, [sp, #0x20]
               	ldr	x20, [sp], #0x30
               	ret
               	sub	x0, x20, #0xc
               	sxtw	x0, w0
               	add	x0, x0, x0, lsl #1
               	cmn	x0, #0x15
               	b.eq	<addr>
               	mov	x0, #0x3                // =3
               	ldp	x29, x30, [sp, #0x20]
               	ldr	x20, [sp], #0x30
               	ret
               	add	x0, x20, #0xeb
               	sxtb	x0, w0
               	sub	x1, x20, #0xff0
               	sxth	x1, w1
               	mov	x2, #0x64               // =100
               	madd	x0, x0, x2, x1
               	mov	x17, #-0x162b           // =-5675
               	cmp	w0, w17
               	b.eq	<addr>
               	mov	x0, #0x4                // =4
               	ldp	x29, x30, [sp, #0x20]
               	ldr	x20, [sp], #0x30
               	ret
               	mov	x0, #0x0                // =0
               	ldp	x29, x30, [sp, #0x20]
               	ldr	x20, [sp], #0x30
               	ret
