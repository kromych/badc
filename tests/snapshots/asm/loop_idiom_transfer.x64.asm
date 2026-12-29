
loop_idiom_transfer.x64:	file format elf64-x86-64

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

<main>:
               	subq	$0x48, %rsp
               	movabsq	$0x7f7f7f7f7f7f7f7f, %rax # imm = 0x7F7F7F7F7F7F7F7F
               	movq	%rax, %cs:(%rsp)
               	movq	%rax, %cs:0x8(%rsp)
               	movq	%rax, 0x10(%rsp)
               	movq	%rax, 0x18(%rsp)
               	movq	%rax, 0x20(%rsp)
               	movq	%rax, 0x28(%rsp)
               	movq	%rax, 0x30(%rsp)
               	movq	%rax, 0x38(%rsp)
               	xorl	%eax, %eax
               	cmpb	$0x7f, (%rsp,%rax)
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x40, %eax
               	jl	<addr>
               	movabsq	$0x7f7f7f7f7f7f7f7f, %rax # imm = 0x7F7F7F7F7F7F7F7F
               	movq	%rax, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movq	%rax, 0x10(%rsp)
               	movq	%rax, 0x18(%rsp)
               	movq	%rax, 0x20(%rsp)
               	movq	%rax, 0x28(%rsp)
               	movq	%rax, 0x30(%rsp)
               	movq	%rax, 0x38(%rsp)
               	xorl	%eax, %eax
               	cmpb	$0x7f, (%rsp,%rax)
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x40, %eax
               	jl	<addr>
               	movabsq	$0x7f7f7f7f7f7f7f7f, %rax # imm = 0x7F7F7F7F7F7F7F7F
               	movq	%rax, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movq	%rax, 0x10(%rsp)
               	movq	%rax, 0x18(%rsp)
               	movq	%rax, 0x20(%rsp)
               	movq	%rax, 0x28(%rsp)
               	movq	%rax, 0x30(%rsp)
               	movq	%rax, 0x38(%rsp)
               	movl	$0x5050505, 0x4(%rsp)   # imm = 0x5050505
               	movl	$0x5050505, 0x8(%rsp)   # imm = 0x5050505
               	leaq	<rip>, %rcx # <addr>
               	movq	$-0x1, <rip> # <addr>
               	movq	$-0x1, <rip> # <addr>
               	movq	$-0x1, <rip> # <addr>
               	vxorps	%xmm14, %xmm14, %xmm14
               	vmovups	%ymm14, (%rcx)
               	movq	$0x0, 0x20(%rcx)
               	xorl	%eax, %eax
               	vzeroupper
               	movl	(%rcx,%rax,4), %edx
               	xorl	%esi, %esi
               	movq	$-0x1, %rdi
               	cmpl	$0xa, %eax
               	cmovgeq	%rdi, %rsi
               	cmpl	%esi, %edx
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	leaq	<rip>, %rcx # <addr>
               	leaq	<rip>, %rdx # <addr>
               	xorl	%eax, %eax
               	vpxor	%xmm0, %xmm0, %xmm0
               	movl	$0x1, %esi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x1, %esi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x2, %esi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x2, %esi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x3, %esi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x3, %esi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x4, %esi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x4, %esi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x5, %esi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x5, %esi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x6, %esi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x6, %esi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x7, %esi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x7, %esi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x8, %esi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x8, %esi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x9, %esi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x9, %esi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0xa, %esi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0xa, %esi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0xb, %esi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0xb, %esi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0xc, %esi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0xc, %esi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0xd, %esi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0xd, %esi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0xe, %esi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0xe, %esi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0xf, %esi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0xf, %esi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x10, %esi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x0, %esi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x11, %esi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x1, %esi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x12, %esi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x2, %esi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x13, %esi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x3, %esi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x14, %esi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x4, %esi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x15, %esi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x5, %esi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x16, %esi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x6, %esi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x17, %esi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x7, %esi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x18, %esi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x8, %esi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x19, %esi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x9, %esi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x1a, %esi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0xa, %esi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x1b, %esi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0xb, %esi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x1c, %esi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0xc, %esi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x1d, %esi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0xd, %esi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x1e, %esi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0xe, %esi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x1f, %esi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0xf, %esi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	vpxor	%xmm1, %xmm1, %xmm1
               	vpaddb	<rip>, %ymm0, %ymm2
               	leaq	(%rcx,%rax), %rsi
               	vmovups	%ymm2, (%rsi)
               	leaq	(%rdx,%rax), %rsi
               	vmovups	%ymm1, (%rsi)
               	vpaddb	<rip>, %ymm0, %ymm0
               	addq	$0x20, %rax
               	cmpq	$0x40, %rax
               	jne	<addr>
               	vzeroupper
               	leaq	<rip>, %rdx # <addr>
               	leaq	<rip>, %rax # <addr>
               	vmovups	(%rax), %ymm14
               	vmovups	%ymm14, (%rdx)
               	movq	%cs:0x20(%rax), %r10
               	movq	%r10, 0x20(%rdx)
               	xorl	%ecx, %ecx
               	movq	%rcx, %rax
               	vzeroupper
               	movsbq	(%rdx,%rax), %rsi
               	leaq	0x1(%rax), %rdi
               	cmpl	$0x28, %eax
               	cmovgeq	%rcx, %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x40, %eax
               	jl	<addr>
               	leaq	(%rsp), %rax
               	vxorps	%xmm14, %xmm14, %xmm14
               	vmovups	%ymm14, (%rax)
               	vmovups	%ymm14, 0x20(%rax)
               	movabsq	$0x101010101010101, %rax # imm = 0x101010101010101
               	movq	%rax, (%rsp)
               	movb	$0x1, 0x8(%rsp)
               	xorl	%eax, %eax
               	vzeroupper
               	addq	$0x48, %rsp
               	retq
               	movl	$0x7, %eax
               	addq	$0x48, %rsp
               	retq
               	movl	$0x6, %eax
               	addq	$0x48, %rsp
               	retq
               	movl	$0x3, %eax
               	addq	$0x48, %rsp
               	retq
               	movl	$0x2, %eax
               	addq	$0x48, %rsp
               	retq
