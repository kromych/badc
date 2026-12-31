
x86_vaes_and_vpclmulqdq_act_per_lane.x64:	file format elf64-x86-64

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

<lanes>:
               	vmovdqa	%xmm0, %xmm3
               	vpcmpeqb	%xmm1, %xmm3, %xmm1
               	vpmovmskb	%xmm1, %eax
               	cmpl	$0xffff, %eax           # imm = 0xFFFF
               	sete	%cl
               	movzbq	%cl, %rcx
               	xorl	%eax, %eax
               	testq	%rcx, %rcx
               	je	<addr>
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpcmpeqb	%xmm2, %xmm0, %xmm0
               	vpmovmskb	%xmm0, %eax
               	cmpl	$0xffff, %eax           # imm = 0xFFFF
               	sete	%al
               	movzbq	%al, %rax
               	vzeroupper
               	retq

<main>:
               	subq	$0x48, %rsp
               	vmovdqu	<rip>, %xmm0
               	vmovdqu	<rip>, %xmm1
               	vmovdqu	<rip>, %xmm2
               	vmovdqu	<rip>, %xmm4
               	vmovdqa	%xmm0, %xmm0
               	vinserti128	$0x1, %xmm1, %ymm0, %ymm3
               	vmovdqa	%xmm2, %xmm0
               	vinserti128	$0x1, %xmm4, %ymm0, %ymm4
               	vmovdqa	%xmm3, %xmm0
               	vmovdqa	%xmm4, %xmm1
               	vaesenc	%xmm1, %xmm0, %xmm0
               	vextracti128	$0x1, %ymm3, %xmm1
               	vextracti128	$0x1, %ymm4, %xmm2
               	vaesenc	%xmm2, %xmm1, %xmm1
               	vmovq	%xmm0, %rax
               	vmovq	%rax, %xmm2
               	vpextrq	$0x1, %xmm0, %rax
               	vmovaps	%xmm2, %xmm0
               	vpinsrq	$0x1, %rax, %xmm0, %xmm0
               	vmovq	%xmm1, %rax
               	vmovq	%rax, %xmm2
               	vpextrq	$0x1, %xmm1, %rax
               	vmovaps	%xmm2, %xmm1
               	vpinsrq	$0x1, %rax, %xmm1, %xmm1
               	vinserti128	$0x1, %xmm1, %ymm0, %ymm0
               	vmovdqu	<rip>, %xmm1
               	vmovdqu	<rip>, %xmm2
               	vmovups	%ymm3, 0x20(%rsp)
               	vmovups	%ymm4, (%rsp)
               	callq	<addr>
               	vmovups	0x20(%rsp), %ymm3
               	vmovups	(%rsp), %ymm4
               	testl	%eax, %eax
               	jne	<addr>
               	vzeroupper
               	movl	$0x1, %eax
               	addq	$0x48, %rsp
               	retq
               	vmovdqa	%xmm3, %xmm0
               	vmovdqa	%xmm4, %xmm1
               	vaesenclast	%xmm1, %xmm0, %xmm0
               	vextracti128	$0x1, %ymm3, %xmm1
               	vextracti128	$0x1, %ymm4, %xmm2
               	vaesenclast	%xmm2, %xmm1, %xmm1
               	vmovq	%xmm0, %rax
               	vmovq	%rax, %xmm2
               	vpextrq	$0x1, %xmm0, %rax
               	vmovaps	%xmm2, %xmm0
               	vpinsrq	$0x1, %rax, %xmm0, %xmm0
               	vmovq	%xmm1, %rax
               	vmovq	%rax, %xmm2
               	vpextrq	$0x1, %xmm1, %rax
               	vmovaps	%xmm2, %xmm1
               	vpinsrq	$0x1, %rax, %xmm1, %xmm1
               	vinserti128	$0x1, %xmm1, %ymm0, %ymm0
               	vmovdqu	<rip>, %xmm1
               	vmovdqu	<rip>, %xmm2
               	vmovups	%ymm3, 0x20(%rsp)
               	vmovups	%ymm4, (%rsp)
               	callq	<addr>
               	vmovups	0x20(%rsp), %ymm3
               	vmovups	(%rsp), %ymm4
               	testl	%eax, %eax
               	jne	<addr>
               	vzeroupper
               	movl	$0x2, %eax
               	addq	$0x48, %rsp
               	retq
               	vmovdqa	%xmm3, %xmm0
               	vmovdqa	%xmm4, %xmm1
               	vaesdec	%xmm1, %xmm0, %xmm0
               	vextracti128	$0x1, %ymm3, %xmm1
               	vextracti128	$0x1, %ymm4, %xmm2
               	vaesdec	%xmm2, %xmm1, %xmm1
               	vmovq	%xmm0, %rax
               	vmovq	%rax, %xmm2
               	vpextrq	$0x1, %xmm0, %rax
               	vmovaps	%xmm2, %xmm0
               	vpinsrq	$0x1, %rax, %xmm0, %xmm0
               	vmovq	%xmm1, %rax
               	vmovq	%rax, %xmm2
               	vpextrq	$0x1, %xmm1, %rax
               	vmovaps	%xmm2, %xmm1
               	vpinsrq	$0x1, %rax, %xmm1, %xmm1
               	vinserti128	$0x1, %xmm1, %ymm0, %ymm0
               	vmovdqu	<rip>, %xmm1
               	vmovdqu	<rip>, %xmm2
               	vmovups	%ymm3, 0x20(%rsp)
               	vmovups	%ymm4, (%rsp)
               	callq	<addr>
               	vmovups	0x20(%rsp), %ymm3
               	vmovups	(%rsp), %ymm4
               	testl	%eax, %eax
               	jne	<addr>
               	vzeroupper
               	movl	$0x3, %eax
               	addq	$0x48, %rsp
               	retq
               	vmovdqa	%xmm3, %xmm0
               	vmovdqa	%xmm4, %xmm1
               	vaesdeclast	%xmm1, %xmm0, %xmm0
               	vextracti128	$0x1, %ymm3, %xmm1
               	vextracti128	$0x1, %ymm4, %xmm2
               	vaesdeclast	%xmm2, %xmm1, %xmm1
               	vmovq	%xmm0, %rax
               	vmovq	%rax, %xmm2
               	vpextrq	$0x1, %xmm0, %rax
               	vmovaps	%xmm2, %xmm0
               	vpinsrq	$0x1, %rax, %xmm0, %xmm0
               	vmovq	%xmm1, %rax
               	vmovq	%rax, %xmm2
               	vpextrq	$0x1, %xmm1, %rax
               	vmovaps	%xmm2, %xmm1
               	vpinsrq	$0x1, %rax, %xmm1, %xmm1
               	vinserti128	$0x1, %xmm1, %ymm0, %ymm0
               	vmovdqu	<rip>, %xmm1
               	vmovdqu	<rip>, %xmm2
               	vmovups	%ymm3, 0x20(%rsp)
               	vmovups	%ymm4, (%rsp)
               	callq	<addr>
               	vmovups	0x20(%rsp), %ymm3
               	vmovups	(%rsp), %ymm4
               	testl	%eax, %eax
               	jne	<addr>
               	vzeroupper
               	movl	$0x4, %eax
               	addq	$0x48, %rsp
               	retq
               	vmovdqa	%xmm3, %xmm0
               	vmovdqa	%xmm4, %xmm1
               	vpclmulqdq	$0x0, %xmm1, %xmm0, %xmm0
               	vextracti128	$0x1, %ymm3, %xmm1
               	vextracti128	$0x1, %ymm4, %xmm2
               	vpclmulqdq	$0x0, %xmm2, %xmm1, %xmm1
               	vmovq	%xmm0, %rax
               	vmovq	%rax, %xmm2
               	vpextrq	$0x1, %xmm0, %rax
               	vmovaps	%xmm2, %xmm0
               	vpinsrq	$0x1, %rax, %xmm0, %xmm0
               	vmovq	%xmm1, %rax
               	vmovq	%rax, %xmm2
               	vpextrq	$0x1, %xmm1, %rax
               	vmovaps	%xmm2, %xmm1
               	vpinsrq	$0x1, %rax, %xmm1, %xmm1
               	vinserti128	$0x1, %xmm1, %ymm0, %ymm0
               	vmovdqu	<rip>, %xmm1
               	vmovdqu	<rip>, %xmm2
               	vmovups	%ymm3, 0x20(%rsp)
               	vmovups	%ymm4, (%rsp)
               	callq	<addr>
               	vmovups	0x20(%rsp), %ymm3
               	vmovups	(%rsp), %ymm4
               	testl	%eax, %eax
               	jne	<addr>
               	vzeroupper
               	movl	$0x5, %eax
               	addq	$0x48, %rsp
               	retq
               	vmovdqa	%xmm3, %xmm0
               	vmovdqa	%xmm4, %xmm1
               	vpclmulqdq	$0x11, %xmm1, %xmm0, %xmm0
               	vextracti128	$0x1, %ymm3, %xmm1
               	vextracti128	$0x1, %ymm4, %xmm2
               	vpclmulqdq	$0x11, %xmm2, %xmm1, %xmm1
               	vmovq	%xmm0, %rax
               	vmovq	%rax, %xmm2
               	vpextrq	$0x1, %xmm0, %rax
               	vmovaps	%xmm2, %xmm0
               	vpinsrq	$0x1, %rax, %xmm0, %xmm0
               	vmovq	%xmm1, %rax
               	vmovq	%rax, %xmm2
               	vpextrq	$0x1, %xmm1, %rax
               	vmovaps	%xmm2, %xmm1
               	vpinsrq	$0x1, %rax, %xmm1, %xmm1
               	vinserti128	$0x1, %xmm1, %ymm0, %ymm0
               	vmovdqu	<rip>, %xmm1
               	vmovdqu	<rip>, %xmm2
               	vmovups	%ymm3, 0x20(%rsp)
               	vmovups	%ymm4, (%rsp)
               	callq	<addr>
               	vmovups	0x20(%rsp), %ymm3
               	vmovups	(%rsp), %ymm4
               	testl	%eax, %eax
               	jne	<addr>
               	vzeroupper
               	movl	$0x6, %eax
               	addq	$0x48, %rsp
               	retq
               	vmovdqa	%xmm3, %xmm0
               	vmovdqa	%xmm4, %xmm1
               	vaesenc	%xmm1, %xmm0, %xmm0
               	vextracti128	$0x1, %ymm3, %xmm1
               	vextracti128	$0x1, %ymm4, %xmm2
               	vaesenc	%xmm2, %xmm1, %xmm1
               	vmovq	%xmm0, %rax
               	vmovq	%rax, %xmm2
               	vpextrq	$0x1, %xmm0, %rax
               	vmovaps	%xmm2, %xmm0
               	vpinsrq	$0x1, %rax, %xmm0, %xmm0
               	vmovq	%xmm1, %rax
               	vmovq	%rax, %xmm2
               	vpextrq	$0x1, %xmm1, %rax
               	vmovaps	%xmm2, %xmm1
               	vpinsrq	$0x1, %rax, %xmm1, %xmm1
               	vinserti128	$0x1, %xmm1, %ymm0, %ymm0
               	vzeroupper
               	vpcmpeqb	<rip>, %xmm0, %xmm0
               	vpmovmskb	%xmm0, %eax
               	xorl	%ecx, %ecx
               	movl	$0x7, %edx
               	cmpl	$0xffff, %eax           # imm = 0xFFFF
               	cmovneq	%rdx, %rcx
               	movq	%rcx, %rax
               	addq	$0x48, %rsp
               	retq
