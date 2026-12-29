
sse_floating_lanes_follow_the_sdm.x64:	file format elf64-x86-64

Disassembly of section .text:

<_start>:
               	xorl	%ebp, %ebp
               	movq	%rsp, %rdi
               	movl	$<entry_off>, %esi
               	callq	<addr>
               	ud2
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3

<singles>:
               	subq	$0x78, %rsp
               	movups	%xmm0, 0x30(%rsp)
               	movups	%xmm1, 0x20(%rsp)
               	movl	$0x3d, %edi
               	callq	<addr>
               	movups	0x30(%rsp), %xmm0
               	movups	0x20(%rsp), %xmm1
               	vaddps	%xmm1, %xmm0, %xmm2
               	movups	%xmm2, (%rsp)
               	movq	<rip>, %rax # <addr>
               	vpextrb	$0x0, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x1, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x2, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x3, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x4, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x6(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x7(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x8(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x9(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xa(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xb(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xc(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xd(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xe(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xf(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	vsubps	%xmm1, %xmm0, %xmm2
               	movups	%xmm2, (%rsp)
               	movq	<rip>, %rax # <addr>
               	vpextrb	$0x0, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x1, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x2, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x3, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x4, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x6(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x7(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x8(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x9(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xa(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xb(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xc(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xd(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xe(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xf(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	vmulps	%xmm1, %xmm0, %xmm2
               	movups	%xmm2, (%rsp)
               	movq	<rip>, %rax # <addr>
               	vpextrb	$0x0, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x1, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x2, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x3, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x4, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x6(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x7(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x8(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x9(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xa(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xb(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xc(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xd(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xe(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xf(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	vdivps	%xmm1, %xmm0, %xmm2
               	movups	%xmm2, (%rsp)
               	movq	<rip>, %rax # <addr>
               	vpextrb	$0x0, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x1, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x2, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x3, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x4, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x6(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x7(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x8(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x9(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xa(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xb(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xc(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xd(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xe(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xf(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	vaddss	%xmm1, %xmm0, %xmm2
               	movups	%xmm2, (%rsp)
               	movq	<rip>, %rax # <addr>
               	vpextrb	$0x0, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x1, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x2, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x3, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x4, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x6(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x7(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x8(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x9(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xa(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xb(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xc(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xd(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xe(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xf(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	vsubss	%xmm1, %xmm0, %xmm2
               	movups	%xmm2, (%rsp)
               	movq	<rip>, %rax # <addr>
               	vpextrb	$0x0, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x1, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x2, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x3, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x4, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x6(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x7(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x8(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x9(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xa(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xb(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xc(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xd(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xe(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xf(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	vmulss	%xmm1, %xmm0, %xmm2
               	movups	%xmm2, (%rsp)
               	movq	<rip>, %rax # <addr>
               	vpextrb	$0x0, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x1, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x2, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x3, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x4, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x6(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x7(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x8(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x9(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xa(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xb(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xc(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xd(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xe(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xf(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	vdivss	%xmm1, %xmm0, %xmm2
               	movups	%xmm2, (%rsp)
               	movq	<rip>, %rax # <addr>
               	vpextrb	$0x0, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x1, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x2, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x3, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x4, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x6(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x7(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x8(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x9(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xa(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xb(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xc(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xd(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xe(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xf(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	sqrtps	%xmm0, %xmm2
               	movups	%xmm2, (%rsp)
               	movq	<rip>, %rax # <addr>
               	vpextrb	$0x0, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x1, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x2, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x3, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x4, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x6(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x7(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x8(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x9(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xa(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xb(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xc(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xd(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xe(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xf(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	vsqrtss	%xmm0, %xmm0, %xmm2
               	movups	%xmm2, (%rsp)
               	movq	<rip>, %rax # <addr>
               	vpextrb	$0x0, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x1, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x2, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x3, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x4, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x6(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x7(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x8(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x9(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xa(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xb(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xc(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xd(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xe(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xf(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	movups	%xmm0, 0x30(%rsp)
               	movups	%xmm1, 0x20(%rsp)
               	movl	$0x3d, %edi
               	callq	<addr>
               	movups	0x30(%rsp), %xmm0
               	movups	0x20(%rsp), %xmm1
               	movl	%eax, %ecx
               	andl	$0x1, %ecx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	movl	%eax, %edx
               	andl	$0x4, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	%edx
               	orl	%edx, %ecx
               	movl	%eax, %edx
               	andl	$0x8, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	$0x2, %edx
               	orl	%edx, %ecx
               	movl	%eax, %edx
               	andl	$0x10, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	$0x3, %edx
               	orl	%edx, %ecx
               	andl	$0x20, %eax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	shll	$0x4, %eax
               	orl	%eax, %ecx
               	movl	%ecx, 0x48(%rsp)
               	movq	<rip>, %rax # <addr>
               	movzbq	0x48(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x49(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x4a(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x4b(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	movups	%xmm0, 0x30(%rsp)
               	movups	%xmm1, 0x20(%rsp)
               	movl	$0x3d, %edi
               	callq	<addr>
               	movups	0x30(%rsp), %xmm0
               	movups	0x20(%rsp), %xmm1
               	vminps	%xmm1, %xmm0, %xmm2
               	movups	%xmm2, (%rsp)
               	movq	<rip>, %rax # <addr>
               	vpextrb	$0x0, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x1, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x2, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x3, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x4, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x6(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x7(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x8(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x9(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xa(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xb(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xc(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xd(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xe(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xf(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	vmaxps	%xmm1, %xmm0, %xmm2
               	movups	%xmm2, (%rsp)
               	movq	<rip>, %rax # <addr>
               	vpextrb	$0x0, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x1, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x2, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x3, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x4, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x6(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x7(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x8(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x9(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xa(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xb(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xc(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xd(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xe(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xf(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	vminss	%xmm1, %xmm0, %xmm2
               	movups	%xmm2, (%rsp)
               	movq	<rip>, %rax # <addr>
               	vpextrb	$0x0, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x1, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x2, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x3, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x4, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x6(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x7(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x8(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x9(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xa(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xb(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xc(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xd(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xe(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xf(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	vmaxss	%xmm1, %xmm0, %xmm2
               	movups	%xmm2, (%rsp)
               	movq	<rip>, %rax # <addr>
               	vpextrb	$0x0, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x1, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x2, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x3, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x4, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x6(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x7(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x8(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x9(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xa(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xb(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xc(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xd(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xe(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xf(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	movups	%xmm0, 0x30(%rsp)
               	movups	%xmm1, 0x20(%rsp)
               	movl	$0x3d, %edi
               	callq	<addr>
               	movups	0x30(%rsp), %xmm0
               	movups	0x20(%rsp), %xmm1
               	movl	%eax, %ecx
               	andl	$0x1, %ecx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	movl	%eax, %edx
               	andl	$0x4, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	%edx
               	orl	%edx, %ecx
               	movl	%eax, %edx
               	andl	$0x8, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	$0x2, %edx
               	orl	%edx, %ecx
               	movl	%eax, %edx
               	andl	$0x10, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	$0x3, %edx
               	orl	%edx, %ecx
               	andl	$0x20, %eax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	shll	$0x4, %eax
               	orl	%eax, %ecx
               	movl	%ecx, 0x48(%rsp)
               	movq	<rip>, %rax # <addr>
               	movzbq	0x48(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x49(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x4a(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x4b(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	movups	%xmm0, 0x30(%rsp)
               	movups	%xmm1, 0x20(%rsp)
               	movl	$0x3d, %edi
               	callq	<addr>
               	movups	0x30(%rsp), %xmm0
               	movups	0x20(%rsp), %xmm1
               	vcmpeqps	%xmm1, %xmm0, %xmm2
               	movups	%xmm2, (%rsp)
               	movq	<rip>, %rax # <addr>
               	vpextrb	$0x0, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x1, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x2, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x3, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x4, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x6(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x7(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x8(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x9(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xa(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xb(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xc(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xd(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xe(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xf(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	vcmpltps	%xmm1, %xmm0, %xmm2
               	movups	%xmm2, (%rsp)
               	movq	<rip>, %rax # <addr>
               	vpextrb	$0x0, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x1, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x2, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x3, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x4, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x6(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x7(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x8(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x9(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xa(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xb(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xc(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xd(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xe(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xf(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	vcmpleps	%xmm1, %xmm0, %xmm2
               	movups	%xmm2, (%rsp)
               	movq	<rip>, %rax # <addr>
               	vpextrb	$0x0, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x1, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x2, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x3, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x4, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x6(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x7(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x8(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x9(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xa(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xb(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xc(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xd(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xe(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xf(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	vcmpltps	%xmm0, %xmm1, %xmm2
               	movups	%xmm2, (%rsp)
               	movq	<rip>, %rax # <addr>
               	vpextrb	$0x0, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x1, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x2, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x3, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x4, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x6(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x7(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x8(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x9(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xa(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xb(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xc(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xd(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xe(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xf(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	vcmpleps	%xmm0, %xmm1, %xmm2
               	movups	%xmm2, (%rsp)
               	movq	<rip>, %rax # <addr>
               	vpextrb	$0x0, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x1, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x2, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x3, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x4, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x6(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x7(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x8(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x9(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xa(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xb(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xc(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xd(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xe(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xf(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	vcmpneqps	%xmm1, %xmm0, %xmm2
               	movups	%xmm2, (%rsp)
               	movq	<rip>, %rax # <addr>
               	vpextrb	$0x0, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x1, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x2, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x3, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x4, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x6(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x7(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x8(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x9(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xa(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xb(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xc(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xd(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xe(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xf(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	vcmpnltps	%xmm1, %xmm0, %xmm2
               	movups	%xmm2, (%rsp)
               	movq	<rip>, %rax # <addr>
               	vpextrb	$0x0, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x1, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x2, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x3, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x4, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x6(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x7(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x8(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x9(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xa(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xb(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xc(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xd(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xe(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xf(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	vcmpnleps	%xmm1, %xmm0, %xmm2
               	movups	%xmm2, (%rsp)
               	movq	<rip>, %rax # <addr>
               	vpextrb	$0x0, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x1, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x2, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x3, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x4, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x6(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x7(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x8(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x9(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xa(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xb(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xc(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xd(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xe(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xf(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	vcmpnltps	%xmm0, %xmm1, %xmm2
               	movups	%xmm2, (%rsp)
               	movq	<rip>, %rax # <addr>
               	vpextrb	$0x0, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x1, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x2, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x3, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x4, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x6(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x7(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x8(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x9(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xa(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xb(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xc(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xd(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xe(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xf(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	vcmpnleps	%xmm0, %xmm1, %xmm2
               	movups	%xmm2, (%rsp)
               	movq	<rip>, %rax # <addr>
               	vpextrb	$0x0, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x1, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x2, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x3, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x4, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x6(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x7(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x8(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x9(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xa(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xb(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xc(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xd(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xe(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xf(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	vcmpordps	%xmm1, %xmm0, %xmm2
               	movups	%xmm2, (%rsp)
               	movq	<rip>, %rax # <addr>
               	vpextrb	$0x0, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x1, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x2, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x3, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x4, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x6(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x7(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x8(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x9(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xa(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xb(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xc(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xd(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xe(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xf(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	vcmpunordps	%xmm1, %xmm0, %xmm2
               	movups	%xmm2, (%rsp)
               	movq	<rip>, %rax # <addr>
               	vpextrb	$0x0, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x1, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x2, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x3, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x4, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x6(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x7(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x8(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x9(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xa(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xb(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xc(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xd(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xe(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xf(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	vcmpeqss	%xmm1, %xmm0, %xmm2
               	movups	%xmm2, (%rsp)
               	movq	<rip>, %rax # <addr>
               	vpextrb	$0x0, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x1, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x2, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x3, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x4, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x6(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x7(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x8(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x9(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xa(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xb(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xc(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xd(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xe(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xf(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	vcmpltss	%xmm1, %xmm0, %xmm2
               	movups	%xmm2, (%rsp)
               	movq	<rip>, %rax # <addr>
               	vpextrb	$0x0, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x1, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x2, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x3, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x4, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x6(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x7(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x8(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x9(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xa(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xb(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xc(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xd(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xe(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xf(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	vcmpltss	%xmm0, %xmm1, %xmm2
               	vmovd	%xmm2, %eax
               	movslq	%eax, %rax
               	movapd	%xmm0, %xmm2
               	vpinsrd	$0x0, %eax, %xmm2, %xmm2
               	movups	%xmm2, (%rsp)
               	movq	<rip>, %rax # <addr>
               	vpextrb	$0x0, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x1, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x2, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x3, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x4, %xmm0, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x6(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x7(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x8(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x9(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xa(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xb(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xc(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xd(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xe(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xf(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	vcmpnless	%xmm0, %xmm1, %xmm2
               	vmovd	%xmm2, %eax
               	movslq	%eax, %rax
               	movapd	%xmm0, %xmm2
               	vpinsrd	$0x0, %eax, %xmm2, %xmm2
               	movups	%xmm2, (%rsp)
               	movq	<rip>, %rax # <addr>
               	vpextrb	$0x0, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x1, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x2, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x3, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x4, %xmm0, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x6(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x7(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x8(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x9(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xa(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xb(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xc(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xd(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xe(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xf(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	vcmpunordss	%xmm1, %xmm0, %xmm2
               	movups	%xmm2, (%rsp)
               	movq	<rip>, %rax # <addr>
               	vpextrb	$0x0, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x1, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x2, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x3, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x4, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x6(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x7(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x8(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x9(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xa(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xb(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xc(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xd(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xe(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xf(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	movups	%xmm0, 0x30(%rsp)
               	movups	%xmm1, 0x20(%rsp)
               	movl	$0x3d, %edi
               	callq	<addr>
               	movups	0x30(%rsp), %xmm0
               	movups	0x20(%rsp), %xmm1
               	movl	%eax, %ecx
               	andl	$0x1, %ecx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	movl	%eax, %edx
               	andl	$0x4, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	%edx
               	orl	%edx, %ecx
               	movl	%eax, %edx
               	andl	$0x8, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	$0x2, %edx
               	orl	%edx, %ecx
               	movl	%eax, %edx
               	andl	$0x10, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	$0x3, %edx
               	orl	%edx, %ecx
               	andl	$0x20, %eax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	shll	$0x4, %eax
               	orl	%eax, %ecx
               	movl	%ecx, 0x48(%rsp)
               	movq	<rip>, %rax # <addr>
               	movzbq	0x48(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x49(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x4a(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x4b(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	movups	%xmm0, 0x30(%rsp)
               	movups	%xmm1, 0x20(%rsp)
               	movl	$0x3d, %edi
               	callq	<addr>
               	movups	0x30(%rsp), %xmm0
               	movups	0x20(%rsp), %xmm1
               	xorl	%eax, %eax
               	vmovaps	%xmm0, %xmm2
               	vmovaps	%xmm1, %xmm3
               	comiss	%xmm2, %xmm3
               	jb	<addr>
               	vmovaps	%xmm0, %xmm2
               	vmovaps	%xmm1, %xmm3
               	comiss	%xmm3, %xmm2
               	setae	%al
               	movzbq	%al, %rax
               	movl	%eax, 0x48(%rsp)
               	movq	<rip>, %rax # <addr>
               	movzbq	0x48(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x49(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x4a(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x4b(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	vmovaps	%xmm0, %xmm2
               	vmovaps	%xmm1, %xmm3
               	comiss	%xmm2, %xmm3
               	seta	%al
               	movzbq	%al, %rax
               	movl	%eax, 0x48(%rsp)
               	movq	<rip>, %rax # <addr>
               	movzbq	0x48(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x49(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x4a(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x4b(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	vmovaps	%xmm0, %xmm2
               	vmovaps	%xmm1, %xmm3
               	comiss	%xmm2, %xmm3
               	setae	%al
               	movzbq	%al, %rax
               	movl	%eax, 0x48(%rsp)
               	movq	<rip>, %rax # <addr>
               	movzbq	0x48(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x49(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x4a(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x4b(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	vmovaps	%xmm0, %xmm2
               	vmovaps	%xmm1, %xmm3
               	comiss	%xmm3, %xmm2
               	seta	%al
               	movzbq	%al, %rax
               	movl	%eax, 0x48(%rsp)
               	movq	<rip>, %rax # <addr>
               	movzbq	0x48(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x49(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x4a(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x4b(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	vmovaps	%xmm0, %xmm2
               	vmovaps	%xmm1, %xmm3
               	comiss	%xmm3, %xmm2
               	setae	%al
               	movzbq	%al, %rax
               	movl	%eax, 0x48(%rsp)
               	movq	<rip>, %rax # <addr>
               	movzbq	0x48(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x49(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x4a(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x4b(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	xorl	%eax, %eax
               	vmovaps	%xmm0, %xmm2
               	vmovaps	%xmm1, %xmm3
               	comiss	%xmm2, %xmm3
               	jb	<addr>
               	vmovaps	%xmm0, %xmm2
               	vmovaps	%xmm1, %xmm3
               	comiss	%xmm3, %xmm2
               	setae	%al
               	movzbq	%al, %rax
               	testq	%rax, %rax
               	sete	%al
               	movzbq	%al, %rax
               	movl	%eax, 0x48(%rsp)
               	movq	<rip>, %rax # <addr>
               	movzbq	0x48(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x49(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x4a(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x4b(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	movups	%xmm0, 0x30(%rsp)
               	movups	%xmm1, 0x20(%rsp)
               	movl	$0x3d, %edi
               	callq	<addr>
               	movups	0x30(%rsp), %xmm0
               	movups	0x20(%rsp), %xmm1
               	movl	%eax, %ecx
               	andl	$0x1, %ecx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	movl	%eax, %edx
               	andl	$0x4, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	%edx
               	orl	%edx, %ecx
               	movl	%eax, %edx
               	andl	$0x8, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	$0x2, %edx
               	orl	%edx, %ecx
               	movl	%eax, %edx
               	andl	$0x10, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	$0x3, %edx
               	orl	%edx, %ecx
               	andl	$0x20, %eax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	shll	$0x4, %eax
               	orl	%eax, %ecx
               	movl	%ecx, 0x48(%rsp)
               	movq	<rip>, %rax # <addr>
               	movzbq	0x48(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x49(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x4a(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x4b(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	movups	%xmm0, 0x30(%rsp)
               	movups	%xmm1, 0x20(%rsp)
               	movl	$0x3d, %edi
               	callq	<addr>
               	movups	0x30(%rsp), %xmm0
               	movups	0x20(%rsp), %xmm1
               	vmovaps	%xmm0, %xmm2
               	vmovaps	%xmm1, %xmm3
               	ucomiss	%xmm3, %xmm2
               	sete	%al
               	movzbq	%al, %rax
               	setnp	%r10b
               	movzbq	%r10b, %r10
               	andq	%r10, %rax
               	movl	%eax, 0x48(%rsp)
               	movq	<rip>, %rax # <addr>
               	movzbq	0x48(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x49(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x4a(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x4b(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	vmovaps	%xmm0, %xmm2
               	vmovaps	%xmm1, %xmm3
               	ucomiss	%xmm2, %xmm3
               	seta	%al
               	movzbq	%al, %rax
               	movl	%eax, 0x48(%rsp)
               	movq	<rip>, %rax # <addr>
               	movzbq	0x48(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x49(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x4a(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x4b(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	vmovaps	%xmm0, %xmm2
               	vmovaps	%xmm1, %xmm3
               	ucomiss	%xmm2, %xmm3
               	setae	%al
               	movzbq	%al, %rax
               	movl	%eax, 0x48(%rsp)
               	movq	<rip>, %rax # <addr>
               	movzbq	0x48(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x49(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x4a(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x4b(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	vmovaps	%xmm0, %xmm2
               	vmovaps	%xmm1, %xmm3
               	ucomiss	%xmm3, %xmm2
               	seta	%al
               	movzbq	%al, %rax
               	movl	%eax, 0x48(%rsp)
               	movq	<rip>, %rax # <addr>
               	movzbq	0x48(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x49(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x4a(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x4b(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	vmovaps	%xmm0, %xmm2
               	vmovaps	%xmm1, %xmm3
               	ucomiss	%xmm3, %xmm2
               	setae	%al
               	movzbq	%al, %rax
               	movl	%eax, 0x48(%rsp)
               	movq	<rip>, %rax # <addr>
               	movzbq	0x48(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x49(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x4a(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x4b(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	vmovaps	%xmm0, %xmm2
               	vmovaps	%xmm1, %xmm3
               	ucomiss	%xmm3, %xmm2
               	setne	%al
               	movzbq	%al, %rax
               	setp	%r10b
               	movzbq	%r10b, %r10
               	orq	%r10, %rax
               	movl	%eax, 0x48(%rsp)
               	movq	<rip>, %rax # <addr>
               	movzbq	0x48(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x49(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x4a(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x4b(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	movups	%xmm0, 0x30(%rsp)
               	movups	%xmm1, 0x20(%rsp)
               	movl	$0x3d, %edi
               	callq	<addr>
               	movups	0x30(%rsp), %xmm0
               	movups	0x20(%rsp), %xmm1
               	movl	%eax, %ecx
               	andl	$0x1, %ecx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	movl	%eax, %edx
               	andl	$0x4, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	%edx
               	orl	%edx, %ecx
               	movl	%eax, %edx
               	andl	$0x8, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	$0x2, %edx
               	orl	%edx, %ecx
               	movl	%eax, %edx
               	andl	$0x10, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	$0x3, %edx
               	orl	%edx, %ecx
               	andl	$0x20, %eax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	shll	$0x4, %eax
               	orl	%eax, %ecx
               	movl	%ecx, 0x48(%rsp)
               	movq	<rip>, %rax # <addr>
               	movzbq	0x48(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x49(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x4a(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x4b(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	movups	%xmm0, 0x30(%rsp)
               	movups	%xmm1, 0x20(%rsp)
               	movl	$0x3d, %edi
               	callq	<addr>
               	movups	0x30(%rsp), %xmm0
               	movups	0x20(%rsp), %xmm1
               	cvtss2si	%xmm0, %eax
               	movl	%eax, 0x48(%rsp)
               	movq	<rip>, %rax # <addr>
               	movzbq	0x48(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x49(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x4a(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x4b(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	cvttss2si	%xmm0, %eax
               	movl	%eax, 0x48(%rsp)
               	movq	<rip>, %rax # <addr>
               	movzbq	0x48(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x49(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x4a(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x4b(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	cvtss2si	%xmm0, %rax
               	movq	%rax, 0x48(%rsp)
               	movq	<rip>, %rax # <addr>
               	movzbq	0x48(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x49(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x4a(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x4b(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x4c(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x4d(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x4e(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x4f(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	cvttss2si	%xmm0, %rax
               	movq	%rax, 0x48(%rsp)
               	movq	<rip>, %rax # <addr>
               	movzbq	0x48(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x49(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x4a(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x4b(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x4c(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x4d(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x4e(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x4f(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	imull	$0x7f4a7c15, %eax, %eax # imm = 0x7F4A7C15
               	movslq	%eax, %rax
               	xorps	%xmm2, %xmm2
               	cvtsi2ss	%rax, %xmm2
               	vinsertps	$0x0, %xmm2, %xmm0, %xmm2 # xmm2 = xmm2[0],xmm0[1,2,3]
               	movups	%xmm2, (%rsp)
               	movq	<rip>, %rax # <addr>
               	vpextrb	$0x0, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x1, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x2, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x3, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x4, %xmm0, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x6(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x7(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x8(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x9(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xa(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xb(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xc(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xd(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xe(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xf(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$-0x61c8864680b583eb, %r11 # imm = 0x9E3779B97F4A7C15
               	imulq	%r11, %rax
               	xorps	%xmm2, %xmm2
               	cvtsi2ss	%rax, %xmm2
               	vinsertps	$0x0, %xmm2, %xmm0, %xmm2 # xmm2 = xmm2[0],xmm0[1,2,3]
               	movups	%xmm2, (%rsp)
               	movq	<rip>, %rax # <addr>
               	vpextrb	$0x0, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x1, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x2, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x3, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x4, %xmm0, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x6(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x7(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x8(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x9(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xa(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xb(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xc(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xd(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xe(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xf(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	cvtps2dq	%xmm0, %xmm2
               	movups	%xmm2, (%rsp)
               	movq	<rip>, %rax # <addr>
               	vpextrb	$0x0, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x1, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x2, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x3, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x4, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x6(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x7(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x8(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x9(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xa(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xb(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xc(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xd(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xe(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xf(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	cvttps2dq	%xmm0, %xmm2
               	movups	%xmm2, (%rsp)
               	movq	<rip>, %rax # <addr>
               	vpextrb	$0x0, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x1, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x2, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x3, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x4, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x6(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x7(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x8(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x9(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xa(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xb(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xc(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xd(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xe(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xf(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	cvtdq2ps	%xmm0, %xmm2
               	movups	%xmm2, (%rsp)
               	movq	<rip>, %rax # <addr>
               	vpextrb	$0x0, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x1, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x2, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x3, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x4, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x6(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x7(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x8(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x9(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xa(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xb(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xc(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xd(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xe(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xf(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	cvtps2pd	%xmm0, %xmm2
               	movups	%xmm2, 0x10(%rsp)
               	movq	<rip>, %rax # <addr>
               	vpextrb	$0x0, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x1, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x2, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x3, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x4, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x15(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x16(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x17(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x18(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x19(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x1a(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x1b(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x1c(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x1d(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x1e(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x1f(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	movups	%xmm0, 0x30(%rsp)
               	movups	%xmm1, 0x20(%rsp)
               	movl	$0x3d, %edi
               	callq	<addr>
               	movups	0x30(%rsp), %xmm0
               	movups	0x20(%rsp), %xmm1
               	movl	%eax, %ecx
               	andl	$0x1, %ecx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	movl	%eax, %edx
               	andl	$0x4, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	%edx
               	orl	%edx, %ecx
               	movl	%eax, %edx
               	andl	$0x8, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	$0x2, %edx
               	orl	%edx, %ecx
               	movl	%eax, %edx
               	andl	$0x10, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	$0x3, %edx
               	orl	%edx, %ecx
               	andl	$0x20, %eax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	shll	$0x4, %eax
               	orl	%eax, %ecx
               	movl	%ecx, 0x48(%rsp)
               	movq	<rip>, %rax # <addr>
               	movzbq	0x48(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x49(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x4a(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x4b(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	vpextrd	$0x2, %xmm0, %eax
               	movslq	%eax, %rax
               	vmovd	%eax, %xmm2
               	vmovd	%xmm0, %eax
               	movslq	%eax, %rax
               	movapd	%xmm2, %xmm3
               	vpinsrd	$0x1, %eax, %xmm3, %xmm3
               	vpextrd	$0x3, %xmm1, %eax
               	movslq	%eax, %rax
               	movapd	%xmm3, %xmm4
               	vpinsrd	$0x2, %eax, %xmm4, %xmm4
               	vpextrd	$0x1, %xmm1, %eax
               	movslq	%eax, %rax
               	vpinsrd	$0x3, %eax, %xmm4, %xmm4
               	movups	%xmm4, (%rsp)
               	movq	<rip>, %rax # <addr>
               	vpextrb	$0x0, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x1, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x2, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x3, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x4, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x6(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x7(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x8(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x9(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xa(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xb(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xc(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xd(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xe(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xf(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	vmovd	%xmm0, %eax
               	movslq	%eax, %rax
               	vmovd	%eax, %xmm2
               	vmovd	%xmm1, %eax
               	movslq	%eax, %rax
               	movapd	%xmm2, %xmm3
               	vpinsrd	$0x1, %eax, %xmm3, %xmm3
               	vpextrd	$0x1, %xmm0, %eax
               	movslq	%eax, %rax
               	movapd	%xmm3, %xmm4
               	vpinsrd	$0x2, %eax, %xmm4, %xmm4
               	vpextrd	$0x1, %xmm1, %eax
               	movslq	%eax, %rax
               	vpinsrd	$0x3, %eax, %xmm4, %xmm4
               	movups	%xmm4, (%rsp)
               	movq	<rip>, %rax # <addr>
               	vpextrb	$0x0, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x1, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x2, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x3, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x4, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x6(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x7(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x8(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x9(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xa(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xb(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xc(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xd(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xe(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xf(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	vpextrd	$0x2, %xmm0, %eax
               	movslq	%eax, %rax
               	vmovd	%eax, %xmm2
               	vpextrd	$0x2, %xmm1, %eax
               	movslq	%eax, %rax
               	movapd	%xmm2, %xmm3
               	vpinsrd	$0x1, %eax, %xmm3, %xmm3
               	vpextrd	$0x3, %xmm0, %eax
               	movslq	%eax, %rax
               	movapd	%xmm3, %xmm4
               	vpinsrd	$0x2, %eax, %xmm4, %xmm4
               	vpextrd	$0x3, %xmm1, %eax
               	movslq	%eax, %rax
               	vpinsrd	$0x3, %eax, %xmm4, %xmm4
               	movups	%xmm4, (%rsp)
               	movq	<rip>, %rax # <addr>
               	vpextrb	$0x0, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x1, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x2, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x3, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x4, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x6(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x7(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x8(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x9(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xa(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xb(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xc(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xd(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xe(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xf(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	vpextrd	$0x2, %xmm1, %eax
               	movslq	%eax, %rax
               	vmovd	%eax, %xmm2
               	vpextrd	$0x3, %xmm1, %eax
               	movslq	%eax, %rax
               	movapd	%xmm2, %xmm3
               	vpinsrd	$0x1, %eax, %xmm3, %xmm3
               	vpextrd	$0x2, %xmm0, %eax
               	movslq	%eax, %rax
               	movapd	%xmm3, %xmm4
               	vpinsrd	$0x2, %eax, %xmm4, %xmm4
               	vpextrd	$0x3, %xmm0, %eax
               	movslq	%eax, %rax
               	vpinsrd	$0x3, %eax, %xmm4, %xmm4
               	movups	%xmm4, (%rsp)
               	movq	<rip>, %rax # <addr>
               	vpextrb	$0x0, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x1, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x2, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x3, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x4, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x6(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x7(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x8(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x9(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xa(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xb(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xc(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xd(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xe(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xf(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	vmovd	%xmm0, %eax
               	movslq	%eax, %rax
               	vmovd	%eax, %xmm2
               	vpextrd	$0x1, %xmm0, %eax
               	movslq	%eax, %rax
               	movapd	%xmm2, %xmm3
               	vpinsrd	$0x1, %eax, %xmm3, %xmm3
               	vmovd	%xmm1, %eax
               	movslq	%eax, %rax
               	movapd	%xmm3, %xmm4
               	vpinsrd	$0x2, %eax, %xmm4, %xmm4
               	vpextrd	$0x1, %xmm1, %eax
               	movslq	%eax, %rax
               	vpinsrd	$0x3, %eax, %xmm4, %xmm4
               	movups	%xmm4, (%rsp)
               	movq	<rip>, %rax # <addr>
               	vpextrb	$0x0, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x1, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x2, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x3, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x4, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x6(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x7(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x8(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x9(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xa(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xb(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xc(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xd(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xe(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xf(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	vmovd	%xmm1, %eax
               	movslq	%eax, %rax
               	movapd	%xmm0, %xmm2
               	vpinsrd	$0x0, %eax, %xmm2, %xmm2
               	movups	%xmm2, (%rsp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	vmovd	%xmm0, %eax
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	setl	%al
               	movzbq	%al, %rax
               	vpextrd	$0x1, %xmm0, %ecx
               	movslq	%ecx, %rcx
               	testq	%rcx, %rcx
               	setl	%cl
               	movzbq	%cl, %rcx
               	shll	%ecx
               	orl	%ecx, %eax
               	vpextrd	$0x2, %xmm0, %ecx
               	movslq	%ecx, %rcx
               	testq	%rcx, %rcx
               	setl	%cl
               	movzbq	%cl, %rcx
               	shll	$0x2, %ecx
               	orl	%ecx, %eax
               	vpextrd	$0x3, %xmm0, %ecx
               	movslq	%ecx, %rcx
               	testq	%rcx, %rcx
               	setl	%cl
               	movzbq	%cl, %rcx
               	shll	$0x3, %ecx
               	orl	%ecx, %eax
               	movl	%eax, 0x48(%rsp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	0x48(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x4, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	vpextrd	$0x3, %xmm0, %eax
               	movslq	%eax, %rax
               	vmovd	%eax, %xmm2
               	vpextrd	$0x2, %xmm0, %r8d
               	movslq	%r8d, %r8
               	vpinsrd	$0x1, %r8d, %xmm2, %xmm2
               	vpextrd	$0x1, %xmm0, %r9d
               	movslq	%r9d, %r9
               	vpinsrd	$0x2, %r9d, %xmm2, %xmm2
               	vmovd	%xmm0, %r10d
               	movslq	%r10d, %r10
               	movapd	%xmm2, %xmm0
               	vpinsrd	$0x3, %r10d, %xmm0, %xmm0
               	movups	%xmm0, (%rsp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	xorl	%eax, %eax
               	vmovd	%r8d, %xmm0
               	movups	%xmm0, (%rsp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	movzbq	(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	vmovd	%r9d, %xmm0
               	vpbroadcastd	%xmm0, %xmm0
               	movups	%xmm0, (%rsp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	vmovd	%xmm1, %eax
               	movslq	%eax, %rax
               	vmovd	%r10d, %xmm0
               	vpinsrd	$0x1, %r9d, %xmm0, %xmm0
               	vpinsrd	$0x2, %r8d, %xmm0, %xmm0
               	vpinsrd	$0x3, %eax, %xmm0, %xmm0
               	movups	%xmm0, (%rsp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	vmovaps	%xmm1, %xmm0
               	movss	%xmm0, 0x48(%rsp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	0x48(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x4, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	addq	$0x78, %rsp
               	retq

<doubles>:
               	subq	$0x88, %rsp
               	movups	%xmm2, 0x40(%rsp)
               	movups	%xmm0, 0x30(%rsp)
               	movups	%xmm1, 0x20(%rsp)
               	movl	$0x3d, %edi
               	callq	<addr>
               	movups	0x30(%rsp), %xmm0
               	movups	0x20(%rsp), %xmm1
               	vaddpd	%xmm1, %xmm0, %xmm3
               	movups	%xmm3, (%rsp)
               	movq	<rip>, %rax # <addr>
               	vpextrb	$0x0, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x1, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x2, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x3, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x4, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x6(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x7(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x8(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x9(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xa(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xb(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xc(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xd(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xe(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xf(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	vsubpd	%xmm1, %xmm0, %xmm3
               	movups	%xmm3, (%rsp)
               	movq	<rip>, %rax # <addr>
               	vpextrb	$0x0, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x1, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x2, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x3, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x4, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x6(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x7(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x8(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x9(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xa(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xb(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xc(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xd(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xe(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xf(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	vmulpd	%xmm1, %xmm0, %xmm3
               	movups	%xmm3, (%rsp)
               	movq	<rip>, %rax # <addr>
               	vpextrb	$0x0, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x1, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x2, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x3, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x4, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x6(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x7(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x8(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x9(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xa(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xb(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xc(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xd(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xe(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xf(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	vdivpd	%xmm1, %xmm0, %xmm3
               	movups	%xmm3, (%rsp)
               	movq	<rip>, %rax # <addr>
               	vpextrb	$0x0, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x1, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x2, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x3, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x4, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x6(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x7(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x8(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x9(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xa(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xb(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xc(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xd(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xe(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xf(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	vaddsd	%xmm1, %xmm0, %xmm3
               	movups	%xmm3, (%rsp)
               	movq	<rip>, %rax # <addr>
               	vpextrb	$0x0, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x1, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x2, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x3, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x4, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x6(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x7(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x8(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x9(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xa(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xb(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xc(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xd(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xe(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xf(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	vsubsd	%xmm1, %xmm0, %xmm3
               	movups	%xmm3, (%rsp)
               	movq	<rip>, %rax # <addr>
               	vpextrb	$0x0, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x1, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x2, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x3, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x4, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x6(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x7(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x8(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x9(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xa(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xb(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xc(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xd(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xe(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xf(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	vmulsd	%xmm1, %xmm0, %xmm3
               	movups	%xmm3, (%rsp)
               	movq	<rip>, %rax # <addr>
               	vpextrb	$0x0, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x1, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x2, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x3, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x4, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x6(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x7(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x8(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x9(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xa(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xb(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xc(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xd(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xe(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xf(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	vdivsd	%xmm1, %xmm0, %xmm3
               	movups	%xmm3, (%rsp)
               	movq	<rip>, %rax # <addr>
               	vpextrb	$0x0, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x1, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x2, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x3, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x4, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x6(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x7(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x8(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x9(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xa(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xb(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xc(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xd(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xe(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xf(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	sqrtpd	%xmm0, %xmm3
               	movups	%xmm3, (%rsp)
               	movq	<rip>, %rax # <addr>
               	vpextrb	$0x0, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x1, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x2, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x3, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x4, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x6(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x7(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x8(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x9(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xa(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xb(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xc(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xd(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xe(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xf(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	vsqrtsd	%xmm1, %xmm1, %xmm2
               	vmovq	%xmm2, %rax
               	movapd	%xmm0, %xmm3
               	vpinsrq	$0x0, %rax, %xmm3, %xmm3
               	movups	%xmm3, (%rsp)
               	movq	<rip>, %rax # <addr>
               	vpextrb	$0x0, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x1, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x2, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x3, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x4, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x6(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x7(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x8(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x9(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xa(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xb(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xc(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xd(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xe(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xf(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	movups	%xmm0, 0x30(%rsp)
               	movups	%xmm1, 0x20(%rsp)
               	movl	$0x3d, %edi
               	callq	<addr>
               	movups	0x30(%rsp), %xmm0
               	movups	0x20(%rsp), %xmm1
               	movl	%eax, %ecx
               	andl	$0x1, %ecx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	movl	%eax, %edx
               	andl	$0x4, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	%edx
               	orl	%edx, %ecx
               	movl	%eax, %edx
               	andl	$0x8, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	$0x2, %edx
               	orl	%edx, %ecx
               	movl	%eax, %edx
               	andl	$0x10, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	$0x3, %edx
               	orl	%edx, %ecx
               	andl	$0x20, %eax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	shll	$0x4, %eax
               	orl	%eax, %ecx
               	movl	%ecx, 0x58(%rsp)
               	movq	<rip>, %rax # <addr>
               	movzbq	0x58(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x59(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5a(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5b(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	movups	%xmm0, 0x30(%rsp)
               	movups	%xmm1, 0x20(%rsp)
               	movl	$0x3d, %edi
               	callq	<addr>
               	movups	0x30(%rsp), %xmm0
               	movups	0x20(%rsp), %xmm1
               	vminpd	%xmm1, %xmm0, %xmm3
               	movups	%xmm3, (%rsp)
               	movq	<rip>, %rax # <addr>
               	vpextrb	$0x0, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x1, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x2, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x3, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x4, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x6(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x7(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x8(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x9(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xa(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xb(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xc(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xd(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xe(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xf(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	vmaxpd	%xmm1, %xmm0, %xmm3
               	movups	%xmm3, (%rsp)
               	movq	<rip>, %rax # <addr>
               	vpextrb	$0x0, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x1, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x2, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x3, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x4, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x6(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x7(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x8(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x9(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xa(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xb(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xc(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xd(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xe(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xf(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	vminsd	%xmm1, %xmm0, %xmm3
               	movups	%xmm3, (%rsp)
               	movq	<rip>, %rax # <addr>
               	vpextrb	$0x0, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x1, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x2, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x3, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x4, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x6(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x7(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x8(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x9(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xa(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xb(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xc(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xd(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xe(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xf(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	vmaxsd	%xmm1, %xmm0, %xmm3
               	movups	%xmm3, (%rsp)
               	movq	<rip>, %rax # <addr>
               	vpextrb	$0x0, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x1, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x2, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x3, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x4, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x6(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x7(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x8(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x9(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xa(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xb(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xc(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xd(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xe(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xf(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	movups	%xmm0, 0x30(%rsp)
               	movups	%xmm1, 0x20(%rsp)
               	movl	$0x3d, %edi
               	callq	<addr>
               	movups	0x30(%rsp), %xmm0
               	movups	0x20(%rsp), %xmm1
               	movl	%eax, %ecx
               	andl	$0x1, %ecx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	movl	%eax, %edx
               	andl	$0x4, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	%edx
               	orl	%edx, %ecx
               	movl	%eax, %edx
               	andl	$0x8, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	$0x2, %edx
               	orl	%edx, %ecx
               	movl	%eax, %edx
               	andl	$0x10, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	$0x3, %edx
               	orl	%edx, %ecx
               	andl	$0x20, %eax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	shll	$0x4, %eax
               	orl	%eax, %ecx
               	movl	%ecx, 0x58(%rsp)
               	movq	<rip>, %rax # <addr>
               	movzbq	0x58(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x59(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5a(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5b(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	movups	%xmm0, 0x30(%rsp)
               	movups	%xmm1, 0x20(%rsp)
               	movl	$0x3d, %edi
               	callq	<addr>
               	movups	0x30(%rsp), %xmm0
               	movups	0x20(%rsp), %xmm1
               	vcmpeqpd	%xmm1, %xmm0, %xmm3
               	movups	%xmm3, (%rsp)
               	movq	<rip>, %rax # <addr>
               	vpextrb	$0x0, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x1, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x2, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x3, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x4, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x6(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x7(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x8(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x9(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xa(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xb(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xc(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xd(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xe(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xf(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	vcmpltpd	%xmm1, %xmm0, %xmm3
               	movups	%xmm3, (%rsp)
               	movq	<rip>, %rax # <addr>
               	vpextrb	$0x0, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x1, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x2, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x3, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x4, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x6(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x7(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x8(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x9(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xa(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xb(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xc(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xd(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xe(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xf(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	vcmplepd	%xmm1, %xmm0, %xmm3
               	movups	%xmm3, (%rsp)
               	movq	<rip>, %rax # <addr>
               	vpextrb	$0x0, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x1, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x2, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x3, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x4, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x6(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x7(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x8(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x9(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xa(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xb(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xc(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xd(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xe(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xf(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	vcmpltpd	%xmm0, %xmm1, %xmm3
               	movups	%xmm3, (%rsp)
               	movq	<rip>, %rax # <addr>
               	vpextrb	$0x0, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x1, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x2, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x3, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x4, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x6(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x7(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x8(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x9(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xa(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xb(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xc(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xd(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xe(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xf(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	vcmplepd	%xmm0, %xmm1, %xmm3
               	movups	%xmm3, (%rsp)
               	movq	<rip>, %rax # <addr>
               	vpextrb	$0x0, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x1, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x2, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x3, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x4, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x6(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x7(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x8(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x9(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xa(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xb(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xc(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xd(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xe(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xf(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	vcmpneqpd	%xmm1, %xmm0, %xmm3
               	movups	%xmm3, (%rsp)
               	movq	<rip>, %rax # <addr>
               	vpextrb	$0x0, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x1, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x2, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x3, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x4, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x6(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x7(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x8(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x9(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xa(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xb(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xc(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xd(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xe(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xf(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	vcmpnltpd	%xmm1, %xmm0, %xmm3
               	movups	%xmm3, (%rsp)
               	movq	<rip>, %rax # <addr>
               	vpextrb	$0x0, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x1, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x2, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x3, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x4, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x6(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x7(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x8(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x9(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xa(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xb(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xc(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xd(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xe(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xf(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	vcmpnlepd	%xmm1, %xmm0, %xmm3
               	movups	%xmm3, (%rsp)
               	movq	<rip>, %rax # <addr>
               	vpextrb	$0x0, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x1, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x2, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x3, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x4, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x6(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x7(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x8(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x9(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xa(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xb(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xc(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xd(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xe(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xf(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	vcmpnltpd	%xmm0, %xmm1, %xmm3
               	movups	%xmm3, (%rsp)
               	movq	<rip>, %rax # <addr>
               	vpextrb	$0x0, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x1, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x2, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x3, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x4, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x6(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x7(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x8(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x9(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xa(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xb(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xc(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xd(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xe(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xf(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	vcmpnlepd	%xmm0, %xmm1, %xmm3
               	movups	%xmm3, (%rsp)
               	movq	<rip>, %rax # <addr>
               	vpextrb	$0x0, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x1, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x2, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x3, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x4, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x6(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x7(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x8(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x9(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xa(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xb(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xc(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xd(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xe(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xf(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	vcmpordpd	%xmm1, %xmm0, %xmm3
               	movups	%xmm3, (%rsp)
               	movq	<rip>, %rax # <addr>
               	vpextrb	$0x0, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x1, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x2, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x3, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x4, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x6(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x7(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x8(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x9(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xa(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xb(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xc(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xd(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xe(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xf(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	vcmpunordpd	%xmm1, %xmm0, %xmm3
               	movups	%xmm3, (%rsp)
               	movq	<rip>, %rax # <addr>
               	vpextrb	$0x0, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x1, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x2, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x3, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x4, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x6(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x7(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x8(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x9(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xa(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xb(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xc(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xd(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xe(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xf(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	vcmpeqsd	%xmm1, %xmm0, %xmm3
               	movups	%xmm3, (%rsp)
               	movq	<rip>, %rax # <addr>
               	vpextrb	$0x0, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x1, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x2, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x3, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x4, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x6(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x7(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x8(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x9(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xa(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xb(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xc(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xd(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xe(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xf(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	vcmplesd	%xmm1, %xmm0, %xmm3
               	movups	%xmm3, (%rsp)
               	movq	<rip>, %rax # <addr>
               	vpextrb	$0x0, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x1, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x2, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x3, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x4, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x6(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x7(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x8(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x9(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xa(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xb(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xc(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xd(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xe(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xf(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	vcmplesd	%xmm0, %xmm1, %xmm2
               	vmovq	%xmm2, %rax
               	movapd	%xmm0, %xmm3
               	vpinsrq	$0x0, %rax, %xmm3, %xmm3
               	movups	%xmm3, (%rsp)
               	movq	<rip>, %rax # <addr>
               	vpextrb	$0x0, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x1, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x2, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x3, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x4, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x6(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x7(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x8(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x9(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xa(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xb(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xc(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xd(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xe(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xf(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	vcmpnltsd	%xmm0, %xmm1, %xmm2
               	vmovq	%xmm2, %rax
               	movapd	%xmm0, %xmm3
               	vpinsrq	$0x0, %rax, %xmm3, %xmm3
               	movups	%xmm3, (%rsp)
               	movq	<rip>, %rax # <addr>
               	vpextrb	$0x0, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x1, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x2, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x3, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x4, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x6(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x7(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x8(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x9(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xa(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xb(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xc(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xd(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xe(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xf(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	vcmpordsd	%xmm1, %xmm0, %xmm3
               	movups	%xmm3, (%rsp)
               	movq	<rip>, %rax # <addr>
               	vpextrb	$0x0, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x1, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x2, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x3, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x4, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x6(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x7(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x8(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x9(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xa(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xb(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xc(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xd(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xe(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xf(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	movups	%xmm0, 0x30(%rsp)
               	movups	%xmm1, 0x20(%rsp)
               	movl	$0x3d, %edi
               	callq	<addr>
               	movups	0x30(%rsp), %xmm0
               	movups	0x20(%rsp), %xmm1
               	movl	%eax, %ecx
               	andl	$0x1, %ecx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	movl	%eax, %edx
               	andl	$0x4, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	%edx
               	orl	%edx, %ecx
               	movl	%eax, %edx
               	andl	$0x8, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	$0x2, %edx
               	orl	%edx, %ecx
               	movl	%eax, %edx
               	andl	$0x10, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	$0x3, %edx
               	orl	%edx, %ecx
               	andl	$0x20, %eax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	shll	$0x4, %eax
               	orl	%eax, %ecx
               	movl	%ecx, 0x58(%rsp)
               	movq	<rip>, %rax # <addr>
               	movzbq	0x58(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x59(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5a(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5b(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	movups	%xmm0, 0x30(%rsp)
               	movups	%xmm1, 0x20(%rsp)
               	movl	$0x3d, %edi
               	callq	<addr>
               	movups	0x30(%rsp), %xmm0
               	movups	0x20(%rsp), %xmm1
               	xorl	%eax, %eax
               	vmovapd	%xmm0, %xmm2
               	vmovapd	%xmm1, %xmm3
               	comisd	%xmm2, %xmm3
               	jb	<addr>
               	vmovapd	%xmm0, %xmm2
               	vmovapd	%xmm1, %xmm3
               	comisd	%xmm3, %xmm2
               	setae	%cl
               	movzbq	%cl, %rcx
               	movl	%ecx, 0x58(%rsp)
               	movq	<rip>, %rcx # <addr>
               	movzbq	0x58(%rsp), %rdx
               	xorq	%rdx, %rcx
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rcx
               	movzbq	0x59(%rsp), %rdx
               	xorq	%rdx, %rcx
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rcx
               	movzbq	0x5a(%rsp), %rdx
               	xorq	%rdx, %rcx
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rcx
               	movzbq	0x5b(%rsp), %rdx
               	xorq	%rdx, %rcx
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rcx
               	movq	%rcx, <rip> # <addr>
               	vmovapd	%xmm0, %xmm2
               	vmovapd	%xmm1, %xmm3
               	comisd	%xmm2, %xmm3
               	seta	%cl
               	movzbq	%cl, %rcx
               	movl	%ecx, 0x58(%rsp)
               	movq	<rip>, %rcx # <addr>
               	movzbq	0x58(%rsp), %rdx
               	xorq	%rdx, %rcx
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rcx
               	movzbq	0x59(%rsp), %rdx
               	xorq	%rdx, %rcx
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rcx
               	movzbq	0x5a(%rsp), %rdx
               	xorq	%rdx, %rcx
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rcx
               	movzbq	0x5b(%rsp), %rdx
               	xorq	%rdx, %rcx
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rcx
               	movq	%rcx, <rip> # <addr>
               	vmovapd	%xmm0, %xmm2
               	vmovapd	%xmm1, %xmm3
               	comisd	%xmm3, %xmm2
               	setae	%cl
               	movzbq	%cl, %rcx
               	movl	%ecx, 0x58(%rsp)
               	movq	<rip>, %rcx # <addr>
               	movzbq	0x58(%rsp), %rdx
               	xorq	%rdx, %rcx
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rcx
               	movzbq	0x59(%rsp), %rdx
               	xorq	%rdx, %rcx
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rcx
               	movzbq	0x5a(%rsp), %rdx
               	xorq	%rdx, %rcx
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rcx
               	movzbq	0x5b(%rsp), %rdx
               	xorq	%rdx, %rcx
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rcx
               	movq	%rcx, <rip> # <addr>
               	vmovapd	%xmm0, %xmm2
               	vmovapd	%xmm1, %xmm3
               	comisd	%xmm2, %xmm3
               	jb	<addr>
               	vmovapd	%xmm0, %xmm2
               	vmovapd	%xmm1, %xmm3
               	comisd	%xmm3, %xmm2
               	setae	%al
               	movzbq	%al, %rax
               	testq	%rax, %rax
               	sete	%al
               	movzbq	%al, %rax
               	movl	%eax, 0x58(%rsp)
               	movq	<rip>, %rax # <addr>
               	movzbq	0x58(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x59(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5a(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5b(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	movups	%xmm0, 0x30(%rsp)
               	movups	%xmm1, 0x20(%rsp)
               	movl	$0x3d, %edi
               	callq	<addr>
               	movups	0x30(%rsp), %xmm0
               	movups	0x20(%rsp), %xmm1
               	movl	%eax, %ecx
               	andl	$0x1, %ecx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	movl	%eax, %edx
               	andl	$0x4, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	%edx
               	orl	%edx, %ecx
               	movl	%eax, %edx
               	andl	$0x8, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	$0x2, %edx
               	orl	%edx, %ecx
               	movl	%eax, %edx
               	andl	$0x10, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	$0x3, %edx
               	orl	%edx, %ecx
               	andl	$0x20, %eax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	shll	$0x4, %eax
               	orl	%eax, %ecx
               	movl	%ecx, 0x58(%rsp)
               	movq	<rip>, %rax # <addr>
               	movzbq	0x58(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x59(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5a(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5b(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	movups	%xmm0, 0x30(%rsp)
               	movups	%xmm1, 0x20(%rsp)
               	movl	$0x3d, %edi
               	callq	<addr>
               	movups	0x30(%rsp), %xmm0
               	movups	0x20(%rsp), %xmm1
               	vmovapd	%xmm0, %xmm2
               	vmovapd	%xmm1, %xmm3
               	ucomisd	%xmm3, %xmm2
               	sete	%al
               	movzbq	%al, %rax
               	setnp	%r10b
               	movzbq	%r10b, %r10
               	andq	%r10, %rax
               	movl	%eax, 0x58(%rsp)
               	movq	<rip>, %rax # <addr>
               	movzbq	0x58(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x59(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5a(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5b(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	vmovapd	%xmm0, %xmm2
               	vmovapd	%xmm1, %xmm3
               	ucomisd	%xmm2, %xmm3
               	setae	%al
               	movzbq	%al, %rax
               	movl	%eax, 0x58(%rsp)
               	movq	<rip>, %rax # <addr>
               	movzbq	0x58(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x59(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5a(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5b(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	vmovapd	%xmm0, %xmm2
               	vmovapd	%xmm1, %xmm3
               	ucomisd	%xmm3, %xmm2
               	seta	%al
               	movzbq	%al, %rax
               	movl	%eax, 0x58(%rsp)
               	movq	<rip>, %rax # <addr>
               	movzbq	0x58(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x59(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5a(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5b(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	vmovapd	%xmm0, %xmm2
               	vmovapd	%xmm1, %xmm3
               	ucomisd	%xmm3, %xmm2
               	setne	%al
               	movzbq	%al, %rax
               	setp	%r10b
               	movzbq	%r10b, %r10
               	orq	%r10, %rax
               	movl	%eax, 0x58(%rsp)
               	movq	<rip>, %rax # <addr>
               	movzbq	0x58(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x59(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5a(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5b(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	movups	%xmm0, 0x30(%rsp)
               	movups	%xmm1, 0x20(%rsp)
               	movl	$0x3d, %edi
               	callq	<addr>
               	movups	0x30(%rsp), %xmm0
               	movups	0x20(%rsp), %xmm1
               	movl	%eax, %ecx
               	andl	$0x1, %ecx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	movl	%eax, %edx
               	andl	$0x4, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	%edx
               	orl	%edx, %ecx
               	movl	%eax, %edx
               	andl	$0x8, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	$0x2, %edx
               	orl	%edx, %ecx
               	movl	%eax, %edx
               	andl	$0x10, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	$0x3, %edx
               	orl	%edx, %ecx
               	andl	$0x20, %eax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	shll	$0x4, %eax
               	orl	%eax, %ecx
               	movl	%ecx, 0x58(%rsp)
               	movq	<rip>, %rax # <addr>
               	movzbq	0x58(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x59(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5a(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5b(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	movups	%xmm0, 0x30(%rsp)
               	movups	%xmm1, 0x20(%rsp)
               	movl	$0x3d, %edi
               	callq	<addr>
               	movups	0x30(%rsp), %xmm0
               	movups	0x20(%rsp), %xmm1
               	cvtsd2si	%xmm0, %eax
               	movl	%eax, 0x58(%rsp)
               	movq	<rip>, %rax # <addr>
               	movzbq	0x58(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x59(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5a(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5b(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	cvttsd2si	%xmm0, %eax
               	movl	%eax, 0x58(%rsp)
               	movq	<rip>, %rax # <addr>
               	movzbq	0x58(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x59(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5a(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5b(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	cvtsd2si	%xmm0, %rax
               	movq	%rax, 0x58(%rsp)
               	movq	<rip>, %rax # <addr>
               	movzbq	0x58(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x59(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5a(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5b(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5c(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5d(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5e(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5f(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	cvttsd2si	%xmm0, %rax
               	movq	%rax, 0x58(%rsp)
               	movq	<rip>, %rax # <addr>
               	movzbq	0x58(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x59(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5a(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5b(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5c(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5d(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5e(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5f(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	imull	$0x7f4a7c15, %eax, %eax # imm = 0x7F4A7C15
               	movslq	%eax, %rax
               	xorps	%xmm2, %xmm2
               	cvtsi2sd	%rax, %xmm2
               	vmovq	%xmm2, %r11
               	movapd	%xmm0, %xmm3
               	vpinsrq	$0x0, %r11, %xmm3, %xmm3
               	movups	%xmm3, (%rsp)
               	movq	<rip>, %rax # <addr>
               	vpextrb	$0x0, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x1, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x2, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x3, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x4, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x6(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x7(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x8(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x9(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xa(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xb(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xc(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xd(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xe(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xf(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$-0x61c8864680b583eb, %r11 # imm = 0x9E3779B97F4A7C15
               	imulq	%r11, %rax
               	xorps	%xmm2, %xmm2
               	cvtsi2sd	%rax, %xmm2
               	vmovq	%xmm2, %r11
               	movapd	%xmm0, %xmm3
               	vpinsrq	$0x0, %r11, %xmm3, %xmm3
               	movups	%xmm3, (%rsp)
               	movq	<rip>, %rax # <addr>
               	vpextrb	$0x0, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x1, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x2, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x3, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x4, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x6(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x7(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x8(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x9(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xa(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xb(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xc(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xd(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xe(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xf(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	cvtpd2dq	%xmm0, %xmm3
               	movups	%xmm3, (%rsp)
               	movq	<rip>, %rax # <addr>
               	vpextrb	$0x0, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x1, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x2, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x3, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x4, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x6(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x7(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x8(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x9(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xa(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xb(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xc(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xd(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xe(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xf(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	cvttpd2dq	%xmm0, %xmm3
               	movups	%xmm3, (%rsp)
               	movq	<rip>, %rax # <addr>
               	vpextrb	$0x0, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x1, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x2, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x3, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x4, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x6(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x7(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x8(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x9(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xa(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xb(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xc(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xd(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xe(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xf(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	cvtdq2pd	%xmm1, %xmm3
               	movups	%xmm3, (%rsp)
               	movq	<rip>, %rax # <addr>
               	vpextrb	$0x0, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x1, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x2, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x3, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x4, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x6(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x7(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x8(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x9(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xa(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xb(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xc(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xd(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xe(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xf(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	cvtpd2ps	%xmm0, %xmm3
               	movups	%xmm3, 0x10(%rsp)
               	movq	<rip>, %rax # <addr>
               	vpextrb	$0x0, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x1, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x2, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x3, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x4, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x15(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x16(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x17(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x18(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x19(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x1a(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x1b(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x1c(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x1d(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x1e(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x1f(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	vmovapd	%xmm0, %xmm2
               	cvtsd2ss	%xmm2, %xmm2
               	movups	0x40(%rsp), %xmm3
               	vinsertps	$0x0, %xmm2, %xmm3, %xmm2 # xmm2 = xmm2[0],xmm3[1,2,3]
               	movups	%xmm2, (%rsp)
               	movq	<rip>, %rax # <addr>
               	vpextrb	$0x0, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x1, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x2, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x3, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x4, %xmm3, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x6(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x7(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x8(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x9(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xa(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xb(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xc(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xd(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xe(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xf(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	vcvtss2sd	%xmm3, %xmm3, %xmm2
               	vmovq	%xmm2, %r11
               	movapd	%xmm0, %xmm2
               	vpinsrq	$0x0, %r11, %xmm2, %xmm2
               	movups	%xmm2, (%rsp)
               	movq	<rip>, %rax # <addr>
               	vpextrb	$0x0, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x1, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x2, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x3, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x4, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x6(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x7(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x8(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x9(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xa(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xb(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xc(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xd(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xe(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xf(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	movups	%xmm0, 0x30(%rsp)
               	movups	%xmm1, 0x20(%rsp)
               	movl	$0x3d, %edi
               	callq	<addr>
               	movups	0x30(%rsp), %xmm0
               	movups	0x20(%rsp), %xmm1
               	movl	%eax, %ecx
               	andl	$0x1, %ecx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	movl	%eax, %edx
               	andl	$0x4, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	%edx
               	orl	%edx, %ecx
               	movl	%eax, %edx
               	andl	$0x8, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	$0x2, %edx
               	orl	%edx, %ecx
               	movl	%eax, %edx
               	andl	$0x10, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	$0x3, %edx
               	orl	%edx, %ecx
               	andl	$0x20, %eax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	shll	$0x4, %eax
               	orl	%eax, %ecx
               	movl	%ecx, 0x58(%rsp)
               	movq	<rip>, %rax # <addr>
               	movzbq	0x58(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x59(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5a(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5b(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	vmovq	%xmm0, %rax
               	vmovq	%rax, %xmm2
               	vmovq	%xmm1, %rax
               	movapd	%xmm2, %xmm3
               	vpinsrq	$0x1, %rax, %xmm3, %xmm3
               	movups	%xmm3, (%rsp)
               	movq	<rip>, %rax # <addr>
               	vpextrb	$0x0, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x1, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x2, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x3, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x4, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x6(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x7(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x8(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x9(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xa(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xb(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xc(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xd(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xe(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xf(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	vpextrq	$0x1, %xmm0, %rax
               	vmovq	%rax, %xmm2
               	vpextrq	$0x1, %xmm1, %rax
               	movapd	%xmm2, %xmm3
               	vpinsrq	$0x1, %rax, %xmm3, %xmm3
               	movups	%xmm3, (%rsp)
               	movq	<rip>, %rax # <addr>
               	vpextrb	$0x0, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x1, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x2, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x3, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x4, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x6(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x7(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x8(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x9(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xa(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xb(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xc(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xd(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xe(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xf(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	vmovq	%xmm1, %rax
               	movapd	%xmm0, %xmm2
               	vpinsrq	$0x0, %rax, %xmm2, %xmm2
               	movups	%xmm2, (%rsp)
               	movq	<rip>, %rax # <addr>
               	vpextrb	$0x0, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x1, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x2, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x3, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x4, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x6(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x7(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x8(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x9(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xa(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xb(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xc(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xd(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xe(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xf(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	vmovq	%xmm0, %rax
               	testq	%rax, %rax
               	setl	%cl
               	movzbq	%cl, %rcx
               	vpextrq	$0x1, %xmm0, %rax
               	testq	%rax, %rax
               	setl	%al
               	movzbq	%al, %rax
               	shll	%eax
               	orl	%eax, %ecx
               	movl	%ecx, 0x58(%rsp)
               	movq	<rip>, %rax # <addr>
               	movzbq	0x58(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x59(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5a(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5b(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	vpextrq	$0x1, %xmm0, %rax
               	vmovq	%rax, %xmm2
               	vmovq	%xmm0, %rcx
               	movapd	%xmm2, %xmm3
               	vpinsrq	$0x1, %rcx, %xmm3, %xmm3
               	movups	%xmm3, (%rsp)
               	movq	<rip>, %rdx # <addr>
               	vpextrb	$0x0, %xmm2, %esi
               	xorq	%rsi, %rdx
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rdx
               	vpextrb	$0x1, %xmm2, %esi
               	xorq	%rsi, %rdx
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rdx
               	vpextrb	$0x2, %xmm2, %esi
               	xorq	%rsi, %rdx
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rdx
               	vpextrb	$0x3, %xmm2, %esi
               	xorq	%rsi, %rdx
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rdx
               	vpextrb	$0x4, %xmm2, %esi
               	xorq	%rsi, %rdx
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rdx
               	movzbq	0x5(%rsp), %rsi
               	xorq	%rsi, %rdx
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rdx
               	movzbq	0x6(%rsp), %rsi
               	xorq	%rsi, %rdx
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rdx
               	movzbq	0x7(%rsp), %rsi
               	xorq	%rsi, %rdx
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rdx
               	movzbq	0x8(%rsp), %rsi
               	xorq	%rsi, %rdx
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rdx
               	movzbq	0x9(%rsp), %rsi
               	xorq	%rsi, %rdx
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rdx
               	movzbq	0xa(%rsp), %rsi
               	xorq	%rsi, %rdx
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rdx
               	movzbq	0xb(%rsp), %rsi
               	xorq	%rsi, %rdx
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rdx
               	movzbq	0xc(%rsp), %rsi
               	xorq	%rsi, %rdx
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rdx
               	movzbq	0xd(%rsp), %rsi
               	xorq	%rsi, %rdx
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rdx
               	movzbq	0xe(%rsp), %rsi
               	xorq	%rsi, %rdx
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rdx
               	movzbq	0xf(%rsp), %rsi
               	xorq	%rsi, %rdx
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rdx
               	movq	%rdx, <rip> # <addr>
               	movapd	%xmm1, %xmm2
               	vpinsrq	$0x1, %rax, %xmm2, %xmm2
               	movups	%xmm2, (%rsp)
               	movq	<rip>, %rax # <addr>
               	vpextrb	$0x0, %xmm1, %edx
               	xorq	%rdx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x1, %xmm1, %edx
               	xorq	%rdx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x2, %xmm1, %edx
               	xorq	%rdx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x3, %xmm1, %edx
               	xorq	%rdx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x4, %xmm1, %edx
               	xorq	%rdx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5(%rsp), %rdx
               	xorq	%rdx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x6(%rsp), %rdx
               	xorq	%rdx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x7(%rsp), %rdx
               	xorq	%rdx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x8(%rsp), %rdx
               	xorq	%rdx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x9(%rsp), %rdx
               	xorq	%rdx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xa(%rsp), %rdx
               	xorq	%rdx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xb(%rsp), %rdx
               	xorq	%rdx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xc(%rsp), %rdx
               	xorq	%rdx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xd(%rsp), %rdx
               	xorq	%rdx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xe(%rsp), %rdx
               	xorq	%rdx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xf(%rsp), %rdx
               	xorq	%rdx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	movapd	%xmm1, %xmm2
               	vpinsrq	$0x0, %rcx, %xmm2, %xmm2
               	movups	%xmm2, (%rsp)
               	movq	<rip>, %rax # <addr>
               	vpextrb	$0x0, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x1, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x2, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x3, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x4, %xmm2, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x6(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x7(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x8(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x9(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xa(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xb(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xc(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xd(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xe(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xf(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	vpextrq	$0x1, %xmm1, %r8
               	xorl	%eax, %eax
               	vmovq	%r8, %xmm2
               	movups	%xmm2, (%rsp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	movzbq	(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	vmovq	%r8, %xmm2
               	vpbroadcastq	%xmm2, %xmm2
               	movups	%xmm2, (%rsp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	vpmuludq	%xmm1, %xmm0, %xmm0
               	movups	%xmm0, (%rsp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	addq	$0x88, %rsp
               	retq
               	movq	%rax, %rcx
               	jmp	<addr>

<main>:
               	subq	$0x48, %rsp
               	pushq	%rbp
               	pushq	%rbx
               	movabsq	$-0x340d631b7bdddcdb, %rax # imm = 0xCBF29CE484222325
               	movq	%rax, <rip> # <addr>
               	movq	%rax, <rip> # <addr>
               	movq	%rax, <rip> # <addr>
               	movq	%rax, <rip> # <addr>
               	movq	%rax, <rip> # <addr>
               	movq	%rax, <rip> # <addr>
               	movq	%rax, <rip> # <addr>
               	movq	%rax, <rip> # <addr>
               	movq	%rax, <rip> # <addr>
               	movq	%rax, <rip> # <addr>
               	movq	%rax, <rip> # <addr>
               	movq	%rax, <rip> # <addr>
               	xorl	%ebp, %ebp
               	leaq	<rip>, %rax # <addr>
               	movl	(%rax,%rbp,4), %edi
               	callq	<addr>
               	xorl	%ebx, %ebx
               	jmp	<addr>
               	movq	%rax, %xmm4
               	vunpcklpd	%xmm4, %xmm3, %xmm3 # xmm3 = xmm3[0],xmm4[0]
               	movups	%xmm0, 0x30(%rsp)
               	movups	%xmm2, 0x20(%rsp)
               	movups	%xmm3, 0x10(%rsp)
               	movapd	%xmm1, %xmm15
               	movapd	%xmm0, %xmm1
               	movapd	%xmm15, %xmm0
               	nop
               	callq	<addr>
               	movups	0x30(%rsp), %xmm0
               	movups	0x20(%rsp), %xmm2
               	movups	0x10(%rsp), %xmm3
               	movapd	%xmm3, %xmm1
               	movapd	%xmm2, %xmm15
               	movapd	%xmm0, %xmm2
               	movapd	%xmm15, %xmm0
               	callq	<addr>
               	incl	%ebx
               	cmpl	$0x12c, %ebx            # imm = 0x12C
               	jge	<addr>
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$-0x61c8864680b583eb, %r11 # imm = 0x9E3779B97F4A7C15
               	imulq	%r11, %rax
               	movq	%rax, %rcx
               	shrq	$0x3c, %rcx
               	cmpl	$0x5, %ecx
               	jae	<addr>
               	leaq	<rip>, %rdx # <addr>
               	shrq	$0x20, %rax
               	movq	%rax, %rcx
               	shrq	$0x2, %rcx
               	imulq	$0x55555556, %rcx, %rcx # imm = 0x55555556
               	shrq	$0x20, %rcx
               	imulq	$0xc, %rcx, %rcx
               	subq	%rcx, %rax
               	movl	(%rdx,%rax,4), %eax
               	movl	%eax, %ecx
               	andl	$0x7f800000, %ecx       # imm = 0x7F800000
               	cmpl	$0x7f800000, %ecx       # imm = 0x7F800000
               	jne	<addr>
               	testl	$0x7fffff, %eax         # imm = 0x7FFFFF
               	je	<addr>
               	orl	$0x400000, %eax         # imm = 0x400000
               	movl	%eax, 0x48(%rsp)
               	movss	0x48(%rsp), %xmm0
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$-0x61c8864680b583eb, %r11 # imm = 0x9E3779B97F4A7C15
               	imulq	%r11, %rax
               	movq	%rax, %rcx
               	shrq	$0x3c, %rcx
               	cmpl	$0x5, %ecx
               	jae	<addr>
               	leaq	<rip>, %rdx # <addr>
               	shrq	$0x20, %rax
               	movq	%rax, %rcx
               	shrq	$0x2, %rcx
               	imulq	$0x55555556, %rcx, %rcx # imm = 0x55555556
               	shrq	$0x20, %rcx
               	imulq	$0xc, %rcx, %rcx
               	subq	%rcx, %rax
               	movl	(%rdx,%rax,4), %eax
               	movl	%eax, %ecx
               	andl	$0x7f800000, %ecx       # imm = 0x7F800000
               	cmpl	$0x7f800000, %ecx       # imm = 0x7F800000
               	jne	<addr>
               	testl	$0x7fffff, %eax         # imm = 0x7FFFFF
               	je	<addr>
               	orl	$0x400000, %eax         # imm = 0x400000
               	movl	%eax, 0x48(%rsp)
               	movss	0x48(%rsp), %xmm1
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$-0x61c8864680b583eb, %r11 # imm = 0x9E3779B97F4A7C15
               	imulq	%r11, %rax
               	movq	%rax, %rcx
               	shrq	$0x3c, %rcx
               	cmpl	$0x5, %ecx
               	jae	<addr>
               	leaq	<rip>, %rdx # <addr>
               	shrq	$0x20, %rax
               	movq	%rax, %rcx
               	shrq	$0x2, %rcx
               	imulq	$0x55555556, %rcx, %rcx # imm = 0x55555556
               	shrq	$0x20, %rcx
               	imulq	$0xc, %rcx, %rcx
               	subq	%rcx, %rax
               	movl	(%rdx,%rax,4), %eax
               	movl	%eax, %ecx
               	andl	$0x7f800000, %ecx       # imm = 0x7F800000
               	cmpl	$0x7f800000, %ecx       # imm = 0x7F800000
               	jne	<addr>
               	testl	$0x7fffff, %eax         # imm = 0x7FFFFF
               	je	<addr>
               	orl	$0x400000, %eax         # imm = 0x400000
               	movl	%eax, 0x48(%rsp)
               	movss	0x48(%rsp), %xmm2
               	vinsertps	$0x10, %xmm2, %xmm0, %xmm0 # xmm0 = xmm0[0],xmm2[0],xmm0[2,3]
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$-0x61c8864680b583eb, %r11 # imm = 0x9E3779B97F4A7C15
               	imulq	%r11, %rax
               	movq	%rax, %rcx
               	shrq	$0x3c, %rcx
               	cmpl	$0x5, %ecx
               	jae	<addr>
               	leaq	<rip>, %rdx # <addr>
               	shrq	$0x20, %rax
               	movq	%rax, %rcx
               	shrq	$0x2, %rcx
               	imulq	$0x55555556, %rcx, %rcx # imm = 0x55555556
               	shrq	$0x20, %rcx
               	imulq	$0xc, %rcx, %rcx
               	subq	%rcx, %rax
               	movl	(%rdx,%rax,4), %eax
               	movl	%eax, %ecx
               	andl	$0x7f800000, %ecx       # imm = 0x7F800000
               	cmpl	$0x7f800000, %ecx       # imm = 0x7F800000
               	jne	<addr>
               	testl	$0x7fffff, %eax         # imm = 0x7FFFFF
               	je	<addr>
               	orl	$0x400000, %eax         # imm = 0x400000
               	movl	%eax, 0x48(%rsp)
               	movss	0x48(%rsp), %xmm2
               	vinsertps	$0x10, %xmm2, %xmm1, %xmm1 # xmm1 = xmm1[0],xmm2[0],xmm1[2,3]
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$-0x61c8864680b583eb, %r11 # imm = 0x9E3779B97F4A7C15
               	imulq	%r11, %rax
               	movq	%rax, %rcx
               	shrq	$0x3c, %rcx
               	cmpl	$0x5, %ecx
               	jae	<addr>
               	leaq	<rip>, %rdx # <addr>
               	shrq	$0x20, %rax
               	movq	%rax, %rcx
               	shrq	$0x2, %rcx
               	imulq	$0x55555556, %rcx, %rcx # imm = 0x55555556
               	shrq	$0x20, %rcx
               	imulq	$0xc, %rcx, %rcx
               	subq	%rcx, %rax
               	movl	(%rdx,%rax,4), %eax
               	movl	%eax, %ecx
               	andl	$0x7f800000, %ecx       # imm = 0x7F800000
               	cmpl	$0x7f800000, %ecx       # imm = 0x7F800000
               	jne	<addr>
               	testl	$0x7fffff, %eax         # imm = 0x7FFFFF
               	je	<addr>
               	orl	$0x400000, %eax         # imm = 0x400000
               	movl	%eax, 0x48(%rsp)
               	movss	0x48(%rsp), %xmm2
               	vinsertps	$0x20, %xmm2, %xmm0, %xmm0 # xmm0 = xmm0[0,1],xmm2[0],xmm0[3]
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$-0x61c8864680b583eb, %r11 # imm = 0x9E3779B97F4A7C15
               	imulq	%r11, %rax
               	movq	%rax, %rcx
               	shrq	$0x3c, %rcx
               	cmpl	$0x5, %ecx
               	jae	<addr>
               	leaq	<rip>, %rdx # <addr>
               	shrq	$0x20, %rax
               	movq	%rax, %rcx
               	shrq	$0x2, %rcx
               	imulq	$0x55555556, %rcx, %rcx # imm = 0x55555556
               	shrq	$0x20, %rcx
               	imulq	$0xc, %rcx, %rcx
               	subq	%rcx, %rax
               	movl	(%rdx,%rax,4), %eax
               	movl	%eax, %ecx
               	andl	$0x7f800000, %ecx       # imm = 0x7F800000
               	cmpl	$0x7f800000, %ecx       # imm = 0x7F800000
               	jne	<addr>
               	testl	$0x7fffff, %eax         # imm = 0x7FFFFF
               	je	<addr>
               	orl	$0x400000, %eax         # imm = 0x400000
               	movl	%eax, 0x48(%rsp)
               	movss	0x48(%rsp), %xmm2
               	vinsertps	$0x20, %xmm2, %xmm1, %xmm2 # xmm2 = xmm1[0,1],xmm2[0],xmm1[3]
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$-0x61c8864680b583eb, %r11 # imm = 0x9E3779B97F4A7C15
               	imulq	%r11, %rax
               	movq	%rax, %rcx
               	shrq	$0x3c, %rcx
               	cmpl	$0x5, %ecx
               	jae	<addr>
               	leaq	<rip>, %rdx # <addr>
               	shrq	$0x20, %rax
               	movq	%rax, %rcx
               	shrq	$0x2, %rcx
               	imulq	$0x55555556, %rcx, %rcx # imm = 0x55555556
               	shrq	$0x20, %rcx
               	imulq	$0xc, %rcx, %rcx
               	subq	%rcx, %rax
               	movl	(%rdx,%rax,4), %eax
               	movl	%eax, %ecx
               	andl	$0x7f800000, %ecx       # imm = 0x7F800000
               	cmpl	$0x7f800000, %ecx       # imm = 0x7F800000
               	jne	<addr>
               	testl	$0x7fffff, %eax         # imm = 0x7FFFFF
               	je	<addr>
               	orl	$0x400000, %eax         # imm = 0x400000
               	movl	%eax, 0x48(%rsp)
               	movss	0x48(%rsp), %xmm1
               	vinsertps	$0x30, %xmm1, %xmm0, %xmm1 # xmm1 = xmm0[0,1,2],xmm1[0]
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$-0x61c8864680b583eb, %r11 # imm = 0x9E3779B97F4A7C15
               	imulq	%r11, %rax
               	movq	%rax, %rcx
               	shrq	$0x3c, %rcx
               	cmpl	$0x5, %ecx
               	jae	<addr>
               	leaq	<rip>, %rdx # <addr>
               	shrq	$0x20, %rax
               	movq	%rax, %rcx
               	shrq	$0x2, %rcx
               	imulq	$0x55555556, %rcx, %rcx # imm = 0x55555556
               	shrq	$0x20, %rcx
               	imulq	$0xc, %rcx, %rcx
               	subq	%rcx, %rax
               	movl	(%rdx,%rax,4), %eax
               	movl	%eax, %ecx
               	andl	$0x7f800000, %ecx       # imm = 0x7F800000
               	cmpl	$0x7f800000, %ecx       # imm = 0x7F800000
               	jne	<addr>
               	testl	$0x7fffff, %eax         # imm = 0x7FFFFF
               	je	<addr>
               	orl	$0x400000, %eax         # imm = 0x400000
               	movl	%eax, 0x48(%rsp)
               	movss	0x48(%rsp), %xmm0
               	vinsertps	$0x30, %xmm0, %xmm2, %xmm0 # xmm0 = xmm2[0,1,2],xmm0[0]
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$-0x61c8864680b583eb, %rcx # imm = 0x9E3779B97F4A7C15
               	imulq	%rax, %rcx
               	movq	%rcx, %rdx
               	shrq	$0x3c, %rdx
               	cmpl	$0x5, %edx
               	jae	<addr>
               	leaq	<rip>, %rdx # <addr>
               	shrq	$0x20, %rcx
               	movl	$0xba2e8ba3, %eax       # imm = 0xBA2E8BA3
               	imulq	%rcx, %rax
               	shrq	$0x23, %rax
               	imulq	$0xb, %rax, %rax
               	subq	%rax, %rcx
               	movq	(%rdx,%rcx,8), %rax
               	movabsq	$0x7ff0000000000000, %rcx # imm = 0x7FF0000000000000
               	andq	%rax, %rcx
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	cmpq	%r11, %rcx
               	jne	<addr>
               	movabsq	$0xfffffffffffff, %rcx  # imm = 0xFFFFFFFFFFFFF
               	andq	%rax, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movabsq	$0x8000000000000, %r11  # imm = 0x8000000000000
               	orq	%r11, %rax
               	movq	%rax, %xmm2
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$-0x61c8864680b583eb, %rcx # imm = 0x9E3779B97F4A7C15
               	imulq	%rax, %rcx
               	movq	%rcx, %rdx
               	shrq	$0x3c, %rdx
               	cmpl	$0x5, %edx
               	jae	<addr>
               	leaq	<rip>, %rdx # <addr>
               	shrq	$0x20, %rcx
               	movl	$0xba2e8ba3, %eax       # imm = 0xBA2E8BA3
               	imulq	%rcx, %rax
               	shrq	$0x23, %rax
               	imulq	$0xb, %rax, %rax
               	subq	%rax, %rcx
               	movq	(%rdx,%rcx,8), %rax
               	movabsq	$0x7ff0000000000000, %rcx # imm = 0x7FF0000000000000
               	andq	%rax, %rcx
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	cmpq	%r11, %rcx
               	jne	<addr>
               	movabsq	$0xfffffffffffff, %rcx  # imm = 0xFFFFFFFFFFFFF
               	andq	%rax, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movabsq	$0x8000000000000, %r11  # imm = 0x8000000000000
               	orq	%r11, %rax
               	movq	%rax, %xmm3
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$-0x61c8864680b583eb, %rcx # imm = 0x9E3779B97F4A7C15
               	imulq	%rax, %rcx
               	movq	%rcx, %rdx
               	shrq	$0x3c, %rdx
               	cmpl	$0x5, %edx
               	jae	<addr>
               	leaq	<rip>, %rdx # <addr>
               	shrq	$0x20, %rcx
               	movl	$0xba2e8ba3, %eax       # imm = 0xBA2E8BA3
               	imulq	%rcx, %rax
               	shrq	$0x23, %rax
               	imulq	$0xb, %rax, %rax
               	subq	%rax, %rcx
               	movq	(%rdx,%rcx,8), %rax
               	movabsq	$0x7ff0000000000000, %rcx # imm = 0x7FF0000000000000
               	andq	%rax, %rcx
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	cmpq	%r11, %rcx
               	jne	<addr>
               	movabsq	$0xfffffffffffff, %rcx  # imm = 0xFFFFFFFFFFFFF
               	andq	%rax, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movabsq	$0x8000000000000, %r11  # imm = 0x8000000000000
               	orq	%r11, %rax
               	movq	%rax, %xmm4
               	vunpcklpd	%xmm4, %xmm2, %xmm2 # xmm2 = xmm2[0],xmm4[0]
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$-0x61c8864680b583eb, %rcx # imm = 0x9E3779B97F4A7C15
               	imulq	%rax, %rcx
               	movq	%rcx, %rdx
               	shrq	$0x3c, %rdx
               	cmpl	$0x5, %edx
               	jae	<addr>
               	leaq	<rip>, %rdx # <addr>
               	shrq	$0x20, %rcx
               	movl	$0xba2e8ba3, %eax       # imm = 0xBA2E8BA3
               	imulq	%rcx, %rax
               	shrq	$0x23, %rax
               	imulq	$0xb, %rax, %rax
               	subq	%rax, %rcx
               	movq	(%rdx,%rcx,8), %rax
               	movabsq	$0x7ff0000000000000, %rcx # imm = 0x7FF0000000000000
               	andq	%rax, %rcx
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	cmpq	%r11, %rcx
               	jne	<addr>
               	movabsq	$0xfffffffffffff, %rcx  # imm = 0xFFFFFFFFFFFFF
               	andq	%rax, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movabsq	$0x8000000000000, %r11  # imm = 0x8000000000000
               	orq	%r11, %rax
               	jmp	<addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$-0x61c8864680b583eb, %r11 # imm = 0x9E3779B97F4A7C15
               	imulq	%r11, %rax
               	jmp	<addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$-0x61c8864680b583eb, %r11 # imm = 0x9E3779B97F4A7C15
               	imulq	%r11, %rax
               	jmp	<addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$-0x61c8864680b583eb, %r11 # imm = 0x9E3779B97F4A7C15
               	imulq	%r11, %rax
               	jmp	<addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$-0x61c8864680b583eb, %r11 # imm = 0x9E3779B97F4A7C15
               	imulq	%r11, %rax
               	jmp	<addr>
               	shrq	$0x10, %rax
               	jmp	<addr>
               	shrq	$0x10, %rax
               	jmp	<addr>
               	shrq	$0x10, %rax
               	jmp	<addr>
               	shrq	$0x10, %rax
               	jmp	<addr>
               	shrq	$0x10, %rax
               	jmp	<addr>
               	shrq	$0x10, %rax
               	jmp	<addr>
               	shrq	$0x10, %rax
               	nopl	(%rax,%rax)
               	jmp	<addr>
               	shrq	$0x10, %rax
               	jmp	<addr>
               	incq	%rbp
               	cmpl	$0x4, %ebp
               	jl	<addr>
               	xorl	%edi, %edi
               	callq	<addr>
               	xorl	%ecx, %ecx
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x1d353ecce4bb2c4c, %r11 # imm = 0x1D353ECCE4BB2C4C
               	cmpq	%r11, %rax
               	je	<addr>
               	leal	0x1(%rcx), %eax
               	popq	%rbx
               	popq	%rbp
               	addq	$0x48, %rsp
               	retq
               	movl	$0x1, %eax
               	movq	<rip>, %rdx # <addr>
               	movabsq	$0x5f321771cc41bdbe, %r11 # imm = 0x5F321771CC41BDBE
               	cmpq	%r11, %rdx
               	je	<addr>
               	movq	%rax, %rcx
               	jmp	<addr>
               	movl	$0x2, %eax
               	movq	<rip>, %rdx # <addr>
               	movabsq	$0x11856f6ffb76e2b5, %r11 # imm = 0x11856F6FFB76E2B5
               	cmpq	%r11, %rdx
               	je	<addr>
               	movq	%rax, %rcx
               	jmp	<addr>
               	movl	$0x3, %eax
               	movq	<rip>, %rdx # <addr>
               	movabsq	$0x522e63c0d8741325, %r11 # imm = 0x522E63C0D8741325
               	cmpq	%r11, %rdx
               	je	<addr>
               	movq	%rax, %rcx
               	jmp	<addr>
               	movl	$0x4, %eax
               	movq	<rip>, %rdx # <addr>
               	movabsq	$-0x6605217b7e29a463, %r11 # imm = 0x99FADE8481D65B9D
               	cmpq	%r11, %rdx
               	je	<addr>
               	movq	%rax, %rcx
               	jmp	<addr>
               	movl	$0x5, %eax
               	movq	<rip>, %rdx # <addr>
               	movabsq	$-0x476d81e9c79ae31c, %r11 # imm = 0xB8927E1638651CE4
               	cmpq	%r11, %rdx
               	je	<addr>
               	movq	%rax, %rcx
               	jmp	<addr>
               	movl	$0x6, %eax
               	movq	<rip>, %rdx # <addr>
               	movabsq	$0x2592e395939d25fb, %r11 # imm = 0x2592E395939D25FB
               	cmpq	%r11, %rdx
               	je	<addr>
               	movq	%rax, %rcx
               	jmp	<addr>
               	movl	$0x7, %eax
               	movq	<rip>, %rdx # <addr>
               	movabsq	$0x592dd2b653feaafd, %r11 # imm = 0x592DD2B653FEAAFD
               	cmpq	%r11, %rdx
               	je	<addr>
               	movq	%rax, %rcx
               	jmp	<addr>
               	movl	$0x8, %eax
               	movq	<rip>, %rdx # <addr>
               	movabsq	$-0x2c37e8b167510621, %r11 # imm = 0xD3C8174E98AEF9DF
               	cmpq	%r11, %rdx
               	je	<addr>
               	movq	%rax, %rcx
               	jmp	<addr>
               	movl	$0x9, %eax
               	movq	<rip>, %rdx # <addr>
               	movabsq	$-0x2aebe8f0aa8103b, %r11 # imm = 0xFD514170F557EFC5
               	cmpq	%r11, %rdx
               	je	<addr>
               	movq	%rax, %rcx
               	jmp	<addr>
               	movl	$0xa, %eax
               	movq	<rip>, %rdx # <addr>
               	movabsq	$0x4d66a832b7bc62cb, %r11 # imm = 0x4D66A832B7BC62CB
               	cmpq	%r11, %rdx
               	je	<addr>
               	movq	%rax, %rcx
               	jmp	<addr>
               	movl	$0xb, %eax
               	movq	<rip>, %rdx # <addr>
               	movabsq	$0xa3dad741c2e2d3f, %r11 # imm = 0xA3DAD741C2E2D3F
               	cmpq	%r11, %rdx
               	je	<addr>
               	movq	%rax, %rcx
               	jmp	<addr>
               	movabsq	$-0x61c8864680b583eb, %rdx # imm = 0x9E3779B97F4A7C15
               	movsd	<rip>, %xmm5 # <addr>
               	movsd	<rip>, %xmm6 # <addr>
               	movss	<rip>, %xmm4 # <addr>
               	vbroadcastss	%xmm4, %xmm1
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rsi
               	shrq	$0xc, %rsi
               	xorq	%rsi, %rax
               	movq	%rax, %rsi
               	shlq	$0x19, %rsi
               	xorq	%rsi, %rax
               	movq	%rax, %rsi
               	shrq	$0x1b, %rsi
               	xorq	%rsi, %rax
               	movq	%rax, <rip> # <addr>
               	imulq	%rdx, %rax
               	shrq	$0x29, %rax
               	xorps	%xmm0, %xmm0
               	cvtsi2ss	%rax, %xmm0
               	vdivss	<rip>, %xmm0, %xmm0 # <addr>
               	vaddss	%xmm0, %xmm4, %xmm0
               	vbroadcastss	%xmm0, %xmm2
               	vdivps	%xmm2, %xmm1, %xmm3
               	sqrtps	%xmm2, %xmm2
               	vdivps	%xmm2, %xmm1, %xmm2
               	vcvtss2sd	%xmm0, %xmm0, %xmm7
               	cvtss2sd	%xmm3, %xmm3
               	vfmsub213sd	<rip>, %xmm7, %xmm3 # xmm3 = (xmm7 * xmm3) - mem
                                                # <addr>
               	vmovaps	%xmm2, %xmm7
               	vmulss	%xmm2, %xmm7, %xmm2
               	cvtss2sd	%xmm0, %xmm0
               	cvtss2sd	%xmm2, %xmm2
               	vfmsub213sd	<rip>, %xmm2, %xmm0 # xmm0 = (xmm2 * xmm0) - mem
                                                # <addr>
               	comisd	<rip>, %xmm3 # <addr>
               	ja	<addr>
               	comisd	%xmm3, %xmm5
               	ja	<addr>
               	comisd	<rip>, %xmm0 # <addr>
               	ja	<addr>
               	nop
               	comisd	%xmm0, %xmm6
               	ja	<addr>
               	incl	%ecx
               	cmpl	$0xc8, %ecx
               	jl	<addr>
               	xorl	%eax, %eax
               	popq	%rbx
               	popq	%rbp
               	addq	$0x48, %rsp
               	retq
               	movl	$0xd, %eax
               	jmp	<addr>
