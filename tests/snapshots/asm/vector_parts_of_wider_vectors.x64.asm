
vector_parts_of_wider_vectors.x64:	file format elf64-x86-64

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

<lo>:
               	vzeroupper
               	retq

<hi>:
               	vextracti128	$0x1, %ymm0, %xmm0
               	vzeroupper
               	retq

<swapped>:
               	vpextrq	$0x1, %xmm0, %rax
               	vmovq	%rax, %xmm1
               	vmovq	%xmm0, %rax
               	vmovaps	%xmm1, %xmm0
               	vpinsrq	$0x1, %rax, %xmm0, %xmm0
               	vzeroupper
               	retq

<mixed>:
               	vmovq	%xmm0, %rax
               	vmovq	%rax, %xmm1
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpextrq	$0x1, %xmm0, %rax
               	vmovaps	%xmm1, %xmm0
               	vpinsrq	$0x1, %rax, %xmm0, %xmm0
               	vzeroupper
               	retq

<top>:
               	vpermilpd	$0x1, %xmm0, %xmm0 # xmm0 = xmm0[1,0]
               	retq

<bottom>:
               	retq

<upper>:
               	vpermilpd	$0x1, %xmm0, %xmm0 # xmm0 = xmm0[1,0]
               	retq

<main>:
               	subq	$0x48, %rsp
               	movq	$0x64, 0x38(%rsp)
               	movq	0x38(%rsp), %rax
               	vmovq	%rax, %xmm0
               	movq	0x38(%rsp), %rax
               	incq	%rax
               	vpinsrq	$0x1, %rax, %xmm0, %xmm0
               	movq	0x38(%rsp), %rax
               	addq	$0x2, %rax
               	vmovq	%rax, %xmm1
               	movq	0x38(%rsp), %rax
               	addq	$0x3, %rax
               	vpinsrq	$0x1, %rax, %xmm1, %xmm1
               	vinserti128	$0x1, %xmm1, %ymm0, %ymm1
               	vmovups	%ymm1, 0x10(%rsp)
               	vmovaps	%ymm1, %ymm0
               	callq	<addr>
               	vmovups	0x10(%rsp), %ymm1
               	vmovq	%xmm0, %rax
               	cmpq	$0x64, %rax
               	jne	<addr>
               	vpextrq	$0x1, %xmm0, %rax
               	cmpq	$0x65, %rax
               	je	<addr>
               	vzeroupper
               	movl	$0x1, %eax
               	addq	$0x48, %rsp
               	retq
               	vmovups	%ymm1, 0x10(%rsp)
               	vmovaps	%ymm1, %ymm0
               	callq	<addr>
               	vmovups	0x10(%rsp), %ymm1
               	vmovq	%xmm0, %rax
               	cmpq	$0x66, %rax
               	jne	<addr>
               	vpextrq	$0x1, %xmm0, %rax
               	cmpq	$0x67, %rax
               	je	<addr>
               	vzeroupper
               	movl	$0x2, %eax
               	addq	$0x48, %rsp
               	retq
               	vmovups	%ymm1, 0x10(%rsp)
               	vmovaps	%ymm1, %ymm0
               	callq	<addr>
               	vmovups	0x10(%rsp), %ymm1
               	vmovq	%xmm0, %rax
               	cmpq	$0x65, %rax
               	jne	<addr>
               	vpextrq	$0x1, %xmm0, %rax
               	cmpq	$0x64, %rax
               	je	<addr>
               	vzeroupper
               	movl	$0x3, %eax
               	addq	$0x48, %rsp
               	retq
               	vmovaps	%ymm1, %ymm0
               	callq	<addr>
               	vzeroupper
               	vmovq	%xmm0, %rax
               	cmpq	$0x64, %rax
               	jne	<addr>
               	vpextrq	$0x1, %xmm0, %rax
               	cmpq	$0x67, %rax
               	je	<addr>
               	movl	$0x4, %eax
               	addq	$0x48, %rsp
               	retq
               	movq	0x38(%rsp), %rax
               	vmovd	%eax, %xmm0
               	movq	0x38(%rsp), %rax
               	shll	%eax
               	vpinsrd	$0x1, %eax, %xmm0, %xmm0
               	movq	0x38(%rsp), %rax
               	leal	(%rax,%rax,2), %eax
               	vpinsrd	$0x2, %eax, %xmm0, %xmm0
               	movq	0x38(%rsp), %rax
               	shll	$0x2, %eax
               	vmovaps	%xmm0, %xmm1
               	vpinsrd	$0x3, %eax, %xmm1, %xmm1
               	vmovups	%xmm1, 0x20(%rsp)
               	vmovaps	%xmm1, %xmm0
               	callq	<addr>
               	vmovups	0x20(%rsp), %xmm1
               	vmovd	%xmm0, %eax
               	movslq	%eax, %rax
               	cmpq	$0x12c, %rax            # imm = 0x12C
               	jne	<addr>
               	vpextrd	$0x1, %xmm0, %eax
               	movslq	%eax, %rax
               	cmpq	$0x190, %rax            # imm = 0x190
               	je	<addr>
               	movl	$0x5, %eax
               	addq	$0x48, %rsp
               	retq
               	vmovaps	%xmm1, %xmm0
               	callq	<addr>
               	vmovd	%xmm0, %eax
               	movslq	%eax, %rax
               	cmpq	$0x64, %rax
               	jne	<addr>
               	vpextrd	$0x1, %xmm0, %eax
               	movslq	%eax, %rax
               	cmpq	$0xc8, %rax
               	je	<addr>
               	movl	$0x6, %eax
               	addq	$0x48, %rsp
               	retq
               	xorl	%eax, %eax
               	movq	0x38(%rsp), %rdx
               	addl	%eax, %edx
               	movb	%dl, (%rsp,%rax)
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	vmovups	(%rsp), %xmm0
               	callq	<addr>
               	vmovsd	%xmm0, 0x30(%rsp)
               	xorl	%eax, %eax
               	movzbq	0x30(%rsp,%rax), %rsi
               	movq	0x38(%rsp), %rcx
               	addl	$0x8, %ecx
               	addl	%eax, %ecx
               	andl	$0xff, %ecx
               	cmpl	%ecx, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x8, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	addq	$0x48, %rsp
               	retq
               	movl	$0x7, %eax
               	addq	$0x48, %rsp
               	retq
