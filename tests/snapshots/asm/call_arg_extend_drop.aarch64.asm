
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
               	stp	x20, x21, [sp, #-0x50]!
               	stp	x22, x23, [sp, #0x10]
               	stp	x24, x25, [sp, #0x20]
               	stp	x26, x27, [sp, #0x30]
               	stp	x29, x30, [sp, #0x40]
               	add	x29, sp, #0x40
               	mov	x26, x0
               	mov	x27, #0x0               // =0
               	sub	x24, x26, #0x1
               	mov	x25, #0x0               // =0
               	cmp	w24, #0x2
               	b.lt	<addr>
               	sub	x22, x24, #0x1
               	mov	x23, #0x0               // =0
               	cmp	w22, #0x2
               	b.lt	<addr>
               	sub	x20, x22, #0x1
               	mov	x21, #0x0               // =0
               	cmp	w20, #0x2
               	b.lt	<addr>
               	sub	x0, x20, #0x1
               	bl	<addr>
               	sub	x20, x20, #0x2
               	add	x21, x21, x0
               	cmp	w20, #0x2
               	b.ge	<addr>
               	add	x1, x21, x20
               	sub	x22, x22, #0x2
               	add	x23, x23, x1
               	cmp	w22, #0x2
               	b.ge	<addr>
               	add	x1, x23, x22
               	sub	x24, x24, #0x2
               	add	x25, x25, x1
               	cmp	w24, #0x2
               	b.ge	<addr>
               	add	x0, x25, x24
               	sub	x26, x26, #0x2
               	add	x27, x27, x0
               	cmp	w26, #0x2
               	b.ge	<addr>
               	add	x0, x27, x26
               	ldp	x29, x30, [sp, #0x40]
               	ldp	x26, x27, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x50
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
