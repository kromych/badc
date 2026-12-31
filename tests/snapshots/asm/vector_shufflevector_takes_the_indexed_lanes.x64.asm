
vector_shufflevector_takes_the_indexed_lanes.x64:	file format elf64-x86-64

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

<zip>:
               	vpextrb	$0x0, %xmm0, %eax
               	vpinsrb	$0x0, %eax, %xmm2, %xmm2
               	vpextrb	$0x0, %xmm1, %eax
               	vpinsrb	$0x1, %eax, %xmm2, %xmm2
               	vpextrb	$0x1, %xmm0, %eax
               	vpinsrb	$0x2, %eax, %xmm2, %xmm2
               	vpextrb	$0x1, %xmm1, %eax
               	vpinsrb	$0x3, %eax, %xmm2, %xmm2
               	vpextrb	$0x2, %xmm0, %eax
               	vpinsrb	$0x4, %eax, %xmm2, %xmm2
               	vpextrb	$0x2, %xmm1, %eax
               	vpinsrb	$0x5, %eax, %xmm2, %xmm2
               	vpextrb	$0x3, %xmm0, %eax
               	vpinsrb	$0x6, %eax, %xmm2, %xmm2
               	vpextrb	$0x3, %xmm1, %eax
               	vpinsrb	$0x7, %eax, %xmm2, %xmm2
               	vpextrb	$0x4, %xmm0, %eax
               	vpinsrb	$0x8, %eax, %xmm2, %xmm2
               	vpextrb	$0x4, %xmm1, %eax
               	vpinsrb	$0x9, %eax, %xmm2, %xmm2
               	vpextrb	$0x5, %xmm0, %eax
               	vpinsrb	$0xa, %eax, %xmm2, %xmm2
               	vpextrb	$0x5, %xmm1, %eax
               	vpinsrb	$0xb, %eax, %xmm2, %xmm2
               	vpextrb	$0x6, %xmm0, %eax
               	vpinsrb	$0xc, %eax, %xmm2, %xmm2
               	vpextrb	$0x6, %xmm1, %eax
               	vpinsrb	$0xd, %eax, %xmm2, %xmm2
               	vpextrb	$0x7, %xmm0, %eax
               	movapd	%xmm2, %xmm0
               	vpinsrb	$0xe, %eax, %xmm0, %xmm0
               	vpextrb	$0x7, %xmm1, %eax
               	vpinsrb	$0xf, %eax, %xmm0, %xmm0
               	retq

<rev>:
               	vpextrd	$0x3, %xmm0, %eax
               	vmovd	%eax, %xmm1
               	vpextrd	$0x2, %xmm0, %eax
               	vpinsrd	$0x1, %eax, %xmm1, %xmm1
               	vpextrd	$0x1, %xmm0, %eax
               	vpinsrd	$0x2, %eax, %xmm1, %xmm1
               	vmovd	%xmm0, %eax
               	movapd	%xmm1, %xmm0
               	vpinsrd	$0x3, %eax, %xmm0, %xmm0
               	retq

<cat>:
               	vmovd	%xmm0, %eax
               	vmovd	%eax, %xmm2
               	vpextrd	$0x1, %xmm0, %eax
               	vpinsrd	$0x1, %eax, %xmm2, %xmm2
               	vpextrd	$0x2, %xmm0, %eax
               	vpinsrd	$0x2, %eax, %xmm2, %xmm2
               	vpextrd	$0x3, %xmm0, %eax
               	vmovaps	%xmm2, %xmm0
               	vpinsrd	$0x3, %eax, %xmm0, %xmm0
               	vmovd	%xmm1, %eax
               	vmovd	%eax, %xmm2
               	vpextrd	$0x1, %xmm1, %eax
               	vpinsrd	$0x1, %eax, %xmm2, %xmm2
               	vpextrd	$0x2, %xmm1, %eax
               	vpinsrd	$0x2, %eax, %xmm2, %xmm2
               	vpextrd	$0x3, %xmm1, %eax
               	vmovaps	%xmm2, %xmm1
               	vpinsrd	$0x3, %eax, %xmm1, %xmm1
               	vinserti128	$0x1, %xmm1, %ymm0, %ymm0
               	retq

<lo>:
               	vpextrd	$0x3, %xmm1, %eax
               	vmovd	%eax, %xmm1
               	vmovd	%xmm0, %eax
               	movapd	%xmm1, %xmm0
               	vpinsrd	$0x1, %eax, %xmm0, %xmm0
               	retq

<fsh>:
               	vmovd	%xmm1, %eax
               	vmovd	%eax, %xmm2
               	vpextrd	$0x2, %xmm0, %eax
               	movapd	%xmm2, %xmm0
               	vpinsrd	$0x2, %eax, %xmm0, %xmm0
               	vpextrd	$0x1, %xmm1, %eax
               	vpinsrd	$0x3, %eax, %xmm0, %xmm0
               	retq

<main>:
               	subq	$0x40, %rsp
               	pushq	%rbx
               	vmovdqu	<rip>, %xmm0
               	vmovdqu	<rip>, %xmm1
               	callq	<addr>
               	vpextrb	$0x0, %xmm0, %eax
               	imull	$0x1f, %eax, %eax
               	vpextrb	$0x1, %xmm0, %ecx
               	addl	%ecx, %eax
               	imull	$0x1f, %eax, %eax
               	vpextrb	$0x2, %xmm0, %ecx
               	addl	%ecx, %eax
               	imull	$0x1f, %eax, %eax
               	vpextrb	$0x3, %xmm0, %ecx
               	addl	%ecx, %eax
               	imull	$0x1f, %eax, %eax
               	vpextrb	$0x4, %xmm0, %ecx
               	addl	%ecx, %eax
               	imull	$0x1f, %eax, %eax
               	vpextrb	$0x5, %xmm0, %ecx
               	addl	%ecx, %eax
               	imull	$0x1f, %eax, %eax
               	vpextrb	$0x6, %xmm0, %ecx
               	addl	%ecx, %eax
               	imull	$0x1f, %eax, %eax
               	vpextrb	$0x7, %xmm0, %ecx
               	addl	%ecx, %eax
               	imull	$0x1f, %eax, %eax
               	vpextrb	$0x8, %xmm0, %ecx
               	addl	%ecx, %eax
               	imull	$0x1f, %eax, %eax
               	vpextrb	$0x9, %xmm0, %ecx
               	addl	%ecx, %eax
               	imull	$0x1f, %eax, %eax
               	vpextrb	$0xa, %xmm0, %ecx
               	addl	%ecx, %eax
               	imull	$0x1f, %eax, %eax
               	vpextrb	$0xb, %xmm0, %ecx
               	addl	%ecx, %eax
               	imull	$0x1f, %eax, %eax
               	vpextrb	$0xc, %xmm0, %ecx
               	addl	%ecx, %eax
               	imull	$0x1f, %eax, %eax
               	vpextrb	$0xd, %xmm0, %ecx
               	addl	%ecx, %eax
               	imull	$0x1f, %eax, %eax
               	vpextrb	$0xe, %xmm0, %ecx
               	addl	%ecx, %eax
               	imull	$0x1f, %eax, %eax
               	vpextrb	$0xf, %xmm0, %ecx
               	leal	(%rax,%rcx), %ebx
               	vmovdqu	<rip>, %xmm2
               	vmovdqu	<rip>, %xmm3
               	vmovups	%xmm2, 0x30(%rsp)
               	vmovups	%xmm3, 0x20(%rsp)
               	vmovaps	%xmm2, %xmm0
               	callq	<addr>
               	vmovups	0x30(%rsp), %xmm2
               	vmovups	0x20(%rsp), %xmm3
               	vmovaps	%xmm0, %xmm4
               	vmovups	%xmm2, 0x30(%rsp)
               	vmovups	%xmm3, 0x20(%rsp)
               	vmovups	%xmm4, 0x10(%rsp)
               	vmovaps	%xmm2, %xmm0
               	vmovaps	%xmm3, %xmm1
               	callq	<addr>
               	vmovups	0x30(%rsp), %xmm2
               	vmovups	0x20(%rsp), %xmm3
               	vmovups	0x10(%rsp), %xmm4
               	vmovaps	%ymm0, %ymm1
               	vmovups	%xmm4, 0x10(%rsp)
               	vmovups	%ymm1, 0x20(%rsp)
               	vmovaps	%xmm2, %xmm0
               	vmovaps	%xmm3, %xmm1
               	vzeroupper
               	callq	<addr>
               	vmovups	0x10(%rsp), %xmm4
               	vmovups	0x20(%rsp), %ymm1
               	imull	$0x1f, %ebx, %eax
               	vmovd	%xmm4, %ecx
               	movslq	%ecx, %rcx
               	addl	%ecx, %eax
               	imull	$0x1f, %eax, %eax
               	vpextrd	$0x1, %xmm4, %ecx
               	movslq	%ecx, %rcx
               	addl	%ecx, %eax
               	imull	$0x1f, %eax, %eax
               	vpextrd	$0x2, %xmm4, %ecx
               	movslq	%ecx, %rcx
               	addl	%ecx, %eax
               	imull	$0x1f, %eax, %eax
               	vpextrd	$0x3, %xmm4, %ecx
               	movslq	%ecx, %rcx
               	addl	%ecx, %eax
               	imull	$0x1f, %eax, %eax
               	vmovd	%xmm1, %ecx
               	movslq	%ecx, %rcx
               	addl	%ecx, %eax
               	imull	$0x1f, %eax, %eax
               	vpextrd	$0x1, %xmm1, %ecx
               	movslq	%ecx, %rcx
               	addl	%ecx, %eax
               	imull	$0x1f, %eax, %eax
               	vpextrd	$0x2, %xmm1, %ecx
               	movslq	%ecx, %rcx
               	addl	%ecx, %eax
               	imull	$0x1f, %eax, %eax
               	vpextrd	$0x3, %xmm1, %ecx
               	movslq	%ecx, %rcx
               	addl	%ecx, %eax
               	imull	$0x1f, %eax, %eax
               	vextracti128	$0x1, %ymm1, %xmm2
               	vmovd	%xmm2, %ecx
               	movslq	%ecx, %rcx
               	addl	%ecx, %eax
               	imull	$0x1f, %eax, %eax
               	vextracti128	$0x1, %ymm1, %xmm2
               	vpextrd	$0x1, %xmm2, %ecx
               	movslq	%ecx, %rcx
               	addl	%ecx, %eax
               	imull	$0x1f, %eax, %eax
               	vextracti128	$0x1, %ymm1, %xmm2
               	vpextrd	$0x2, %xmm2, %ecx
               	movslq	%ecx, %rcx
               	addl	%ecx, %eax
               	imull	$0x1f, %eax, %eax
               	vextracti128	$0x1, %ymm1, %xmm1
               	vzeroupper
               	vpextrd	$0x3, %xmm1, %ecx
               	movslq	%ecx, %rcx
               	addl	%ecx, %eax
               	imull	$0x1f, %eax, %eax
               	vmovd	%xmm0, %ecx
               	movslq	%ecx, %rcx
               	addl	%ecx, %eax
               	imull	$0x1f, %eax, %eax
               	vpextrd	$0x1, %xmm0, %ecx
               	movslq	%ecx, %rcx
               	leal	(%rax,%rcx), %ebx
               	vmovq	<rip>, %xmm0
               	vmovss	<rip>, %xmm1
               	vinsertps	$0x10, %xmm1, %xmm0, %xmm0 # xmm0 = xmm0[0],xmm1[0],xmm0[2,3]
               	movl	$0x40600000, %eax       # imm = 0x40600000
               	vpinsrd	$0x2, %eax, %xmm0, %xmm0
               	movl	$0x40900000, %eax       # imm = 0x40900000
               	vpinsrd	$0x3, %eax, %xmm0, %xmm0
               	movl	$0xc0000000, %ecx       # imm = 0xC0000000
               	vpinsrd	$0x1, %ecx, %xmm1, %xmm1
               	movl	$0x41100000, %eax       # imm = 0x41100000
               	vpinsrd	$0x3, %eax, %xmm1, %xmm1
               	callq	<addr>
               	imull	$0x1f, %ebx, %eax
               	vmovd	%xmm0, %ecx
               	addl	%ecx, %eax
               	imull	$0x1f, %eax, %eax
               	vpextrd	$0x2, %xmm0, %ecx
               	addl	%ecx, %eax
               	imull	$0x1f, %eax, %eax
               	vpextrd	$0x3, %xmm0, %ecx
               	addl	%ecx, %eax
               	xorl	%ecx, %ecx
               	movl	$0x1, %edx
               	cmpl	$0xcd89f746, %eax       # imm = 0xCD89F746
               	cmovneq	%rdx, %rcx
               	movq	%rcx, %rax
               	popq	%rbx
               	addq	$0x40, %rsp
               	retq
