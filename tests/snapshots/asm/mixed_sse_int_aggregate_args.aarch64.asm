
mixed_sse_int_aggregate_args.aarch64:	file format elf64-littleaarch64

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

<docall>:
               	ldr	d1, [x1]
               	fmov	d2, #2.50000000
               	fcmp	d1, d2
               	b.ne	<addr>
               	ldr	x1, [x1, #0x8]
               	cmp	x1, #0x7
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	ret
               	cmp	x0, #0x4
               	b.eq	<addr>
               	mov	x0, #0x2                // =2
               	b	<addr>
               	ldr	x0, [x2]
               	cmp	x0, #0xb
               	b.ne	<addr>
               	ldr	d1, [x2, #0x8]
               	fmov	d2, #0.50000000
               	fcmp	d1, d2
               	b.eq	<addr>
               	mov	x0, #0x3                // =3
               	b	<addr>
               	fmov	d1, #1.25000000
               	fcmp	d0, d1
               	b.eq	<addr>
               	mov	x0, #0x4                // =4
               	b	<addr>
               	ldr	d0, [x3]
               	fmov	d1, #3.50000000
               	fcmp	d0, d1
               	b.ne	<addr>
               	ldr	d0, [x3, #0x8]
               	fmov	d1, #4.50000000
               	fcmp	d0, d1
               	b.eq	<addr>
               	mov	x0, #0x5                // =5
               	b	<addr>
               	mov	x0, #0x0                // =0
               	b	<addr>

<main>:
               	mov	x0, #0x0                // =0
               	ret
