
x86_fma_nan_operands_keep_their_sign.x64:	file format elf64-x86-64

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

<bits>:
               	subq	$0x18, %rsp
               	movss	%xmm0, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	addq	$0x18, %rsp
               	retq

<val>:
               	subq	$0x18, %rsp
               	movl	%edi, 0x8(%rsp)
               	movss	0x8(%rsp), %xmm0
               	addq	$0x18, %rsp
               	retq

<main>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x40, %rsp
               	pushq	%r14
               	pushq	%rbx
               	subq	$0x80, %rsp
               	andq	$-0x20, %rsp
               	movl	$0x7fc00001, %edi       # imm = 0x7FC00001
               	callq	<addr>
               	vinsertps	$0x0, %xmm0, %xmm0, %xmm14 # xmm14 = xmm0[0,1,2,3]
               	vmovups	%xmm14, -0x18(%rbp)
               	vmovsd	%xmm0, -0x8(%rbp)
               	movl	$0x3f800000, %edi       # imm = 0x3F800000
               	callq	<addr>
               	vmovd	%xmm0, %r11d
               	vmovups	-0x18(%rbp), %xmm14
               	vpinsrd	$0x1, %r11d, %xmm14, %xmm14
               	vmovups	%xmm14, -0x18(%rbp)
               	vmovsd	%xmm0, -0x20(%rbp)
               	movl	$0x7f800003, %edi       # imm = 0x7F800003
               	callq	<addr>
               	vmovd	%xmm0, %r11d
               	vmovups	-0x18(%rbp), %xmm0
               	vpinsrd	$0x2, %r11d, %xmm0, %xmm0
               	vmovsd	-0x8(%rbp), %xmm15
               	vmovd	%xmm15, %r11d
               	vmovaps	%xmm0, %xmm14
               	vpinsrd	$0x3, %r11d, %xmm14, %xmm14
               	vmovups	%xmm14, -0x18(%rbp)
               	movl	$0x40000000, %edi       # imm = 0x40000000
               	callq	<addr>
               	vinsertps	$0x0, %xmm0, %xmm0, %xmm1 # xmm1 = xmm0[0,1,2,3]
               	vinsertps	$0x10, %xmm0, %xmm1, %xmm1 # xmm1 = xmm1[0],xmm0[0],xmm1[2,3]
               	vinsertps	$0x20, %xmm0, %xmm1, %xmm14 # xmm14 = xmm1[0,1],xmm0[0],xmm1[3]
               	vmovups	%xmm14, -0x30(%rbp)
               	movl	$0xffc00002, %edi       # imm = 0xFFC00002
               	callq	<addr>
               	vmovd	%xmm0, %r11d
               	vmovups	-0x30(%rbp), %xmm1
               	vpinsrd	$0x3, %r11d, %xmm1, %xmm1
               	vmovsd	-0x20(%rbp), %xmm2
               	vinsertps	$0x0, %xmm2, %xmm2, %xmm3 # xmm3 = xmm2[0,1,2,3]
               	vinsertps	$0x10, %xmm0, %xmm3, %xmm0 # xmm0 = xmm3[0],xmm0[0],xmm3[2,3]
               	vmovsd	-0x8(%rbp), %xmm15
               	vmovd	%xmm15, %r11d
               	vpinsrd	$0x2, %r11d, %xmm0, %xmm0
               	vinsertps	$0x30, %xmm2, %xmm0, %xmm0 # xmm0 = xmm0[0,1,2],xmm2[0]
               	vmovups	-0x18(%rbp), %xmm2
               	vmovaps	%xmm0, %xmm3
               	vfmadd231ps	%xmm1, %xmm2, %xmm3 # xmm3 = (xmm2 * xmm1) + xmm3
               	vmovups	%xmm3, (%rsp)
               	vmovaps	%xmm0, %xmm3
               	vfmsub231ps	%xmm1, %xmm2, %xmm3 # xmm3 = (xmm2 * xmm1) - xmm3
               	vmovups	%xmm3, 0x10(%rsp)
               	vmovaps	%xmm0, %xmm3
               	vfnmadd231ps	%xmm1, %xmm2, %xmm3 # xmm3 = -(xmm2 * xmm1) + xmm3
               	vmovups	%xmm3, 0x20(%rsp)
               	vmovaps	%xmm0, %xmm3
               	vfnmsub231ps	%xmm1, %xmm2, %xmm3 # xmm3 = -(xmm2 * xmm1) - xmm3
               	vmovups	%xmm3, 0x30(%rsp)
               	vmovaps	%xmm0, %xmm3
               	vfmaddsub231ps	%xmm1, %xmm2, %xmm3 # xmm3 = (xmm2 * xmm1) +/- xmm3
               	vmovups	%xmm3, 0x40(%rsp)
               	vmovaps	%xmm0, %xmm3
               	vfmsubadd231ps	%xmm1, %xmm2, %xmm3 # xmm3 = (xmm2 * xmm1) -/+ xmm3
               	vmovups	%xmm3, 0x50(%rsp)
               	xorl	%ebx, %ebx
               	vmovups	%xmm1, -0x28(%rbp)
               	vmovups	%xmm0, -0x38(%rbp)
               	leaq	(%rsp), %rax
               	movq	%rbx, %rcx
               	shlq	$0x4, %rcx
               	leaq	(%rax,%rcx), %r14
               	vmovss	(%r14), %xmm0
               	callq	<addr>
               	cmpl	$0x7fc00001, %eax       # imm = 0x7FC00001
               	jne	<addr>
               	vmovss	0x4(%r14), %xmm0
               	nopl	(%rax)
               	callq	<addr>
               	cmpl	$0xffc00002, %eax       # imm = 0xFFC00002
               	jne	<addr>
               	vmovss	0x8(%r14), %xmm0
               	callq	<addr>
               	nopl	(%rax,%rax)
               	cmpl	$0x7fc00003, %eax       # imm = 0x7FC00003
               	jne	<addr>
               	vmovss	0xc(%r14), %xmm0
               	callq	<addr>
               	nopw	%cs:(%rax,%rax)
               	cmpl	$0x7fc00001, %eax       # imm = 0x7FC00001
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0x6, %ebx
               	jl	<addr>
               	vmovups	-0x18(%rbp), %xmm0
               	vmovdqa	%xmm0, %xmm1
               	vinserti128	$0x1, %xmm0, %ymm1, %ymm1
               	vmovups	-0x28(%rbp), %xmm0
               	vmovdqa	%xmm0, %xmm2
               	vinserti128	$0x1, %xmm0, %ymm2, %ymm2
               	vmovups	-0x38(%rbp), %xmm0
               	vmovdqa	%xmm0, %xmm3
               	vinserti128	$0x1, %xmm0, %ymm3, %ymm0
               	vmovaps	%ymm0, %ymm3
               	vfnmadd231ps	%ymm2, %ymm1, %ymm3 # ymm3 = -(ymm1 * ymm2) + ymm3
               	vmovups	%ymm3, (%rsp)
               	vmovaps	%ymm0, %ymm3
               	vfmsub231ps	%ymm2, %ymm1, %ymm3 # ymm3 = (ymm1 * ymm2) - ymm3
               	vmovups	%ymm3, 0x20(%rsp)
               	vfmsubadd231ps	%ymm2, %ymm1, %ymm0 # ymm0 = (ymm1 * ymm2) -/+ ymm0
               	vmovups	%ymm0, 0x40(%rsp)
               	xorl	%r14d, %r14d
               	vzeroupper
               	leaq	(%rsp), %rax
               	movq	%r14, %rcx
               	shlq	$0x5, %rcx
               	leaq	(%rax,%rcx), %rbx
               	vmovss	(%rbx), %xmm0
               	callq	<addr>
               	cmpl	$0x7fc00001, %eax       # imm = 0x7FC00001
               	jne	<addr>
               	vmovss	0x4(%rbx), %xmm0
               	callq	<addr>
               	nop
               	cmpl	$0xffc00002, %eax       # imm = 0xFFC00002
               	jne	<addr>
               	vmovss	0x8(%rbx), %xmm0
               	callq	<addr>
               	nopw	%cs:(%rax,%rax)
               	cmpl	$0x7fc00003, %eax       # imm = 0x7FC00003
               	jne	<addr>
               	vmovss	0xc(%rbx), %xmm0
               	callq	<addr>
               	nopw	%cs:(%rax,%rax)
               	cmpl	$0x7fc00001, %eax       # imm = 0x7FC00001
               	jne	<addr>
               	vmovss	0x10(%rbx), %xmm0
               	callq	<addr>
               	nopw	%cs:(%rax,%rax)
               	cmpl	$0x7fc00001, %eax       # imm = 0x7FC00001
               	jne	<addr>
               	vmovss	0x14(%rbx), %xmm0
               	callq	<addr>
               	nopw	%cs:(%rax,%rax)
               	cmpl	$0xffc00002, %eax       # imm = 0xFFC00002
               	jne	<addr>
               	vmovss	0x18(%rbx), %xmm0
               	callq	<addr>
               	nopw	%cs:(%rax,%rax)
               	cmpl	$0x7fc00003, %eax       # imm = 0x7FC00003
               	jne	<addr>
               	vmovss	0x1c(%rbx), %xmm0
               	callq	<addr>
               	nopw	%cs:(%rax,%rax)
               	cmpl	$0x7fc00001, %eax       # imm = 0x7FC00001
               	jne	<addr>
               	incq	%r14
               	cmpl	$0x3, %r14d
               	jl	<addr>
               	movabsq	$0x7ff8000000000001, %rdx # imm = 0x7FF8000000000001
               	movabsq	$-0x7fffffffffffe, %rax # imm = 0xFFF8000000000002
               	vmovq	<rip>, %xmm0
               	movabsq	$0x3ff0000000000000, %rsi # imm = 0x3FF0000000000000
               	vpinsrq	$0x1, %rsi, %xmm0, %xmm0
               	vmovq	<rip>, %xmm2
               	vmovaps	%xmm2, %xmm1
               	vpinsrq	$0x1, %rax, %xmm1, %xmm1
               	vinserti128	$0x1, %xmm1, %ymm0, %ymm0
               	movabsq	$0x4000000000000000, %rcx # imm = 0x4000000000000000
               	vmovq	<rip>, %xmm1
               	vpinsrq	$0x1, %rcx, %xmm1, %xmm1
               	vmovq	<rip>, %xmm3
               	vpinsrq	$0x1, %rcx, %xmm3, %xmm3
               	vinserti128	$0x1, %xmm3, %ymm1, %ymm1
               	vmovaps	%xmm2, %xmm3
               	vpinsrq	$0x1, %rax, %xmm3, %xmm3
               	vpinsrq	$0x1, %rdx, %xmm2, %xmm2
               	vinserti128	$0x1, %xmm2, %ymm3, %ymm2
               	vmovaps	%ymm2, %ymm3
               	vfnmsub231pd	%ymm1, %ymm0, %ymm3 # ymm3 = -(ymm0 * ymm1) - ymm3
               	vmovups	%ymm3, (%rsp)
               	vmovaps	%ymm2, %ymm4
               	vfmsub231pd	%ymm1, %ymm0, %ymm4 # ymm4 = (ymm0 * ymm1) - ymm4
               	vmovups	%ymm4, 0x20(%rsp)
               	vmovaps	%ymm2, %ymm4
               	vfmaddsub231pd	%ymm1, %ymm0, %ymm4 # ymm4 = (ymm0 * ymm1) +/- ymm4
               	vmovups	%ymm4, 0x40(%rsp)
               	vmovaps	%ymm2, %ymm4
               	vfnmadd231pd	%ymm1, %ymm0, %ymm4 # ymm4 = -(ymm0 * ymm1) + ymm4
               	vmovups	%ymm4, 0x60(%rsp)
               	xorl	%ecx, %ecx
               	vmovapd	%xmm3, %xmm4
               	vmovq	%xmm4, %rsi
               	cmpq	%rdx, %rsi
               	je	<addr>
               	vzeroupper
               	leal	0xa(%rcx), %eax
               	leaq	-0x50(%rbp), %rsp
               	popq	%rbx
               	popq	%r14
               	leave
               	retq
               	vpermilpd	$0x1, %xmm3, %xmm4 # xmm4 = xmm3[1,0]
               	vmovq	%xmm4, %rsi
               	cmpq	%rax, %rsi
               	jne	<addr>
               	vextracti128	$0x1, %ymm3, %xmm15
               	vmovapd	%xmm15, %xmm3
               	vmovq	%xmm3, %rsi
               	cmpq	%rax, %rsi
               	jne	<addr>
               	vmovsd	0x18(%rsp), %xmm3
               	vmovq	%xmm3, %rsi
               	cmpq	%rax, %rsi
               	jne	<addr>
               	movl	$0x1, %esi
               	vmovsd	0x20(%rsp), %xmm3
               	vmovq	%xmm3, %rdi
               	cmpq	%rdx, %rdi
               	je	<addr>
               	vzeroupper
               	movq	%rsi, %rcx
               	jmp	<addr>
               	vmovsd	0x28(%rsp), %xmm3
               	vmovq	%xmm3, %rdi
               	cmpq	%rax, %rdi
               	je	<addr>
               	vzeroupper
               	movq	%rsi, %rcx
               	jmp	<addr>
               	vmovsd	0x30(%rsp), %xmm3
               	vmovq	%xmm3, %rdi
               	cmpq	%rax, %rdi
               	je	<addr>
               	vzeroupper
               	movq	%rsi, %rcx
               	jmp	<addr>
               	vmovsd	0x38(%rsp), %xmm3
               	vmovq	%xmm3, %rdi
               	cmpq	%rax, %rdi
               	je	<addr>
               	vzeroupper
               	movq	%rsi, %rcx
               	jmp	<addr>
               	movl	$0x2, %esi
               	vmovsd	0x40(%rsp), %xmm3
               	vmovq	%xmm3, %rdi
               	cmpq	%rdx, %rdi
               	je	<addr>
               	vzeroupper
               	movq	%rsi, %rcx
               	jmp	<addr>
               	vmovsd	0x48(%rsp), %xmm3
               	vmovq	%xmm3, %rdi
               	cmpq	%rax, %rdi
               	je	<addr>
               	vzeroupper
               	movq	%rsi, %rcx
               	jmp	<addr>
               	vmovsd	0x50(%rsp), %xmm3
               	vmovq	%xmm3, %rdi
               	cmpq	%rax, %rdi
               	je	<addr>
               	vzeroupper
               	movq	%rsi, %rcx
               	jmp	<addr>
               	vmovsd	0x58(%rsp), %xmm3
               	vmovq	%xmm3, %rdi
               	cmpq	%rax, %rdi
               	je	<addr>
               	vzeroupper
               	movq	%rsi, %rcx
               	jmp	<addr>
               	movl	$0x3, %esi
               	vmovsd	0x60(%rsp), %xmm3
               	vmovq	%xmm3, %rdi
               	cmpq	%rdx, %rdi
               	je	<addr>
               	vzeroupper
               	movq	%rsi, %rcx
               	jmp	<addr>
               	vmovsd	0x68(%rsp), %xmm3
               	vmovq	%xmm3, %rdi
               	cmpq	%rax, %rdi
               	je	<addr>
               	vzeroupper
               	movq	%rsi, %rcx
               	jmp	<addr>
               	vmovsd	0x70(%rsp), %xmm3
               	vmovq	%xmm3, %rdi
               	cmpq	%rax, %rdi
               	je	<addr>
               	vzeroupper
               	movq	%rsi, %rcx
               	jmp	<addr>
               	vmovsd	0x78(%rsp), %xmm3
               	vmovq	%xmm3, %rdi
               	cmpq	%rax, %rdi
               	je	<addr>
               	vzeroupper
               	movq	%rsi, %rcx
               	jmp	<addr>
               	vmovdqa	%xmm0, %xmm3
               	vmovdqa	%xmm2, %xmm0
               	vzeroupper
               	vfnmadd231pd	%xmm1, %xmm3, %xmm0 # xmm0 = -(xmm3 * xmm1) + xmm0
               	vmovapd	%xmm0, %xmm1
               	vmovq	%xmm1, %rsi
               	cmpq	%rdx, %rsi
               	jne	<addr>
               	vpermilpd	$0x1, %xmm0, %xmm0 # xmm0 = xmm0[1,0]
               	vmovq	%xmm0, %rdx
               	cmpq	%rax, %rdx
               	je	<addr>
               	movl	$0xe, %eax
               	leaq	-0x50(%rbp), %rsp
               	popq	%rbx
               	popq	%r14
               	leave
               	retq
               	movq	%rcx, %rax
               	leaq	-0x50(%rbp), %rsp
               	popq	%rbx
               	popq	%r14
               	leave
               	retq
               	leal	0x7(%r14), %eax
               	leaq	-0x50(%rbp), %rsp
               	popq	%rbx
               	popq	%r14
               	leave
               	retq
               	leal	0x1(%rbx), %eax
               	leaq	-0x50(%rbp), %rsp
               	popq	%rbx
               	popq	%r14
               	leave
               	retq
