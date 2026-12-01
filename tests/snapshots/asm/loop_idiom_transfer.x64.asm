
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
               	subq	$0x58, %rsp
               	leaq	0x10(%rsp), %rdi
               	movl	$0x7f, %esi
               	movl	$0x40, %edx
               	vzeroupper
               	callq	<addr>
               	leaq	0x10(%rsp), %rdi
               	movl	$0x2, %esi
               	movl	$0x10, %edx
               	vzeroupper
               	callq	<addr>
               	xorl	%eax, %eax
               	movsbq	0x10(%rsp,%rax), %rdx
               	nopw	(%rax,%rax)
               	cmpl	$0x2, %edx
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movsbq	0x20(%rsp), %rax
               	cmpl	$0x7f, %eax
               	je	<addr>
               	movl	$0x1, %eax
               	vzeroupper
               	addq	$0x58, %rsp
               	retq
               	leaq	0x10(%rsp), %rdi
               	movl	$0x7f, %esi
               	movl	$0x40, %edx
               	vzeroupper
               	callq	<addr>
               	xorl	%eax, %eax
               	movsbq	0x10(%rsp,%rax), %rdx
               	cmpl	$0x7f, %edx
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x40, %eax
               	jl	<addr>
               	leaq	0x10(%rsp), %rdi
               	movl	$0x7f, %esi
               	movl	$0x40, %edx
               	vzeroupper
               	callq	<addr>
               	xorl	%eax, %eax
               	movsbq	0x10(%rsp,%rax), %rdx
               	cmpl	$0x7f, %edx
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x40, %eax
               	jl	<addr>
               	leaq	0x10(%rsp), %rdi
               	movl	$0x7f, %esi
               	movl	$0x40, %edx
               	vzeroupper
               	callq	<addr>
               	movabsq	$0x303030303030303, %rax # imm = 0x303030303030303
               	movq	%rax, 0x10(%rsp)
               	movl	$0x3030303, 0x18(%rsp)  # imm = 0x3030303
               	xorl	%eax, %eax
               	movsbq	0x10(%rsp,%rax), %rdx
               	nopl	(%rax,%rax)
               	cmpl	$0x3, %edx
               	jne	<addr>
               	incq	%rax
               	cmpl	$0xc, %eax
               	jl	<addr>
               	movsbq	0x1c(%rsp), %rax
               	cmpl	$0x7f, %eax
               	je	<addr>
               	movl	$0x4, %eax
               	vzeroupper
               	addq	$0x58, %rsp
               	retq
               	leaq	0x10(%rsp), %rdi
               	movl	$0x7f, %esi
               	movl	$0x40, %edx
               	vzeroupper
               	callq	<addr>
               	leaq	0x10(%rsp), %rcx
               	movl	$0x5050505, 0x14(%rsp)  # imm = 0x5050505
               	movl	$0x5050505, 0x18(%rsp)  # imm = 0x5050505
               	movsbq	0x13(%rsp), %rax
               	cmpl	$0x7f, %eax
               	jne	<addr>
               	addq	$0x4, %rcx
               	xorl	%eax, %eax
               	movsbq	(%rcx,%rax), %rdx
               	cmpl	$0x5, %edx
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x8, %eax
               	jl	<addr>
               	movsbq	0x1c(%rsp), %rax
               	cmpl	$0x7f, %eax
               	je	<addr>
               	movl	$0x5, %eax
               	vzeroupper
               	addq	$0x58, %rsp
               	retq
               	leaq	<rip>, %rdx # <addr>
               	movq	$-0x1, <rip> # <addr>
               	movq	$-0x1, <rip> # <addr>
               	movq	$-0x1, <rip> # <addr>
               	movq	$-0x1, <rip> # <addr>
               	movq	$-0x1, <rip> # <addr>
               	movq	$-0x1, <rip> # <addr>
               	movq	$-0x1, <rip> # <addr>
               	movq	$-0x1, <rip> # <addr>
               	movq	%rdx, 0x8(%rsp)
               	movq	%rdx, %rdi
               	xorl	%esi, %esi
               	movl	$0x28, %edx
               	vzeroupper
               	callq	<addr>
               	movq	0x8(%rsp), %rdx
               	xorl	%ecx, %ecx
               	movq	%rcx, %rax
               	movl	(%rdx,%rax,4), %esi
               	movq	$-0x1, %rdi
               	cmpl	$0xa, %eax
               	cmovlq	%rcx, %rdi
               	nopl	(%rax)
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movl	$0x40, %ecx
               	leaq	<rip>, %rdx # <addr>
               	leaq	<rip>, %rsi # <addr>
               	xorl	%eax, %eax
               	vpxor	%xmm0, %xmm0, %xmm0
               	movl	$0x1, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x1, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x2, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x2, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x3, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x3, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x4, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x4, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x5, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x5, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x6, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x6, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x7, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x7, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x8, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x8, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x9, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x9, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0xa, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0xa, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0xb, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0xb, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0xc, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0xc, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0xd, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0xd, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0xe, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0xe, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0xf, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0xf, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x10, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x0, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x11, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x1, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x12, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x2, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x13, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x3, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x14, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x4, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x15, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x5, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x16, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x6, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x17, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x7, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x18, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x8, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x19, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x9, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x1a, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0xa, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x1b, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0xb, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x1c, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0xc, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x1d, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0xd, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x1e, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0xe, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x1f, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0xf, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x20, %r11d
               	vmovd	%r11d, %xmm1
               	vpbroadcastb	%xmm1, %ymm1
               	movl	$0x1, %r11d
               	vmovd	%r11d, %xmm2
               	vpbroadcastb	%xmm2, %ymm2
               	vpxor	%xmm3, %xmm3, %xmm3
               	vpaddb	%ymm2, %ymm0, %ymm4
               	leaq	(%rdx,%rax), %rdi
               	vmovups	%ymm4, (%rdi)
               	leaq	(%rsi,%rax), %rdi
               	vmovups	%ymm3, (%rdi)
               	vpaddb	%ymm1, %ymm0, %ymm0
               	addq	$0x20, %rax
               	cmpq	%rcx, %rax
               	jne	<addr>
               	leaq	<rip>, %rdx # <addr>
               	movq	%rdx, 0x8(%rsp)
               	movq	%rdx, %rdi
               	leaq	<rip>, %rsi # <addr>
               	movl	$0x28, %edx
               	vzeroupper
               	callq	<addr>
               	movq	0x8(%rsp), %rdx
               	xorl	%ecx, %ecx
               	movq	%rcx, %rax
               	movsbq	(%rdx,%rax), %rsi
               	leaq	0x1(%rax), %rdi
               	cmpl	$0x28, %eax
               	cmovgeq	%rcx, %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	nop
               	cmpl	$0x40, %eax
               	jl	<addr>
               	leaq	0x10(%rsp), %rdi
               	xorl	%esi, %esi
               	movl	$0x40, %edx
               	vzeroupper
               	callq	<addr>
               	leaq	0x10(%rsp), %rdi
               	movl	$0x1, %esi
               	movl	$0x9, %edx
               	vzeroupper
               	callq	<addr>
               	xorl	%eax, %eax
               	movsbq	0x10(%rsp,%rax), %rdx
               	nopl	(%rax,%rax)
               	cmpl	$0x1, %edx
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x9, %eax
               	jl	<addr>
               	cmpb	$0x0, 0x19(%rsp)
               	je	<addr>
               	movl	$0x9, %eax
               	vzeroupper
               	addq	$0x58, %rsp
               	retq
               	xorl	%eax, %eax
               	vzeroupper
               	addq	$0x58, %rsp
               	retq
               	movl	$0x7, %eax
               	vzeroupper
               	addq	$0x58, %rsp
               	retq
               	movl	$0x6, %eax
               	vzeroupper
               	addq	$0x58, %rsp
               	retq
               	movl	$0x3, %eax
               	vzeroupper
               	addq	$0x58, %rsp
               	retq
               	movl	$0x2, %eax
               	vzeroupper
               	addq	$0x58, %rsp
               	retq
