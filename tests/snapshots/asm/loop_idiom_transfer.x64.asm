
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
               	movq	%rax, 0x10(%rsp)
               	movq	%rax, 0x18(%rsp)
               	movq	%rax, 0x20(%rsp)
               	movq	%rax, 0x28(%rsp)
               	movq	%rax, 0x30(%rsp)
               	movq	%rax, 0x38(%rsp)
               	movabsq	$0x202020202020202, %rax # imm = 0x202020202020202
               	movq	%rax, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	xorl	%eax, %eax
               	cmpb	$0x2, (%rsp,%rax)
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	cmpb	$0x7f, 0x10(%rsp)
               	je	<addr>
               	movl	$0x1, %eax
               	addq	$0x48, %rsp
               	retq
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
               	movq	%rax, %cs:(%rsp)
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
               	movq	%rax, 0x8(%rsp)
               	movq	%rax, 0x10(%rsp)
               	movq	%rax, 0x18(%rsp)
               	movq	%rax, 0x20(%rsp)
               	movq	%rax, 0x28(%rsp)
               	movq	%rax, 0x30(%rsp)
               	movq	%rax, 0x38(%rsp)
               	movabsq	$0x303030303030303, %rax # imm = 0x303030303030303
               	movq	%rax, (%rsp)
               	movl	$0x3030303, 0x8(%rsp)   # imm = 0x3030303
               	xorl	%eax, %eax
               	cmpb	$0x3, (%rsp,%rax)
               	jne	<addr>
               	incq	%rax
               	cmpl	$0xc, %eax
               	jl	<addr>
               	cmpb	$0x7f, 0xc(%rsp)
               	je	<addr>
               	movl	$0x4, %eax
               	addq	$0x48, %rsp
               	retq
               	movabsq	$0x7f7f7f7f7f7f7f7f, %rax # imm = 0x7F7F7F7F7F7F7F7F
               	movq	%rax, 0x10(%rsp)
               	movq	%rax, 0x18(%rsp)
               	movq	%rax, 0x20(%rsp)
               	movq	%rax, 0x28(%rsp)
               	movq	%rax, 0x30(%rsp)
               	movq	%rax, 0x38(%rsp)
               	movabsq	$0x50505057f7f7f7f, %rax # imm = 0x50505057F7F7F7F
               	movq	%rax, (%rsp)
               	movabsq	$0x7f7f7f7f05050505, %rax # imm = 0x7F7F7F7F05050505
               	movq	%rax, 0x8(%rsp)
               	cmpb	$0x7f, 0x3(%rsp)
               	jne	<addr>
               	xorl	%eax, %eax
               	cmpb	$0x5, 0x4(%rsp,%rax)
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x8, %eax
               	jl	<addr>
               	cmpb	$0x7f, 0xc(%rsp)
               	je	<addr>
               	movl	$0x5, %eax
               	addq	$0x48, %rsp
               	retq
               	leaq	<rip>, %rdx # <addr>
               	movq	$-0x1, <rip> # <addr>
               	movq	$-0x1, <rip> # <addr>
               	movq	$-0x1, <rip> # <addr>
               	vxorps	%xmm14, %xmm14, %xmm14
               	vmovups	%ymm14, (%rdx)
               	movq	$0x0, 0x20(%rdx)
               	xorl	%ecx, %ecx
               	movq	%rcx, %rax
               	vzeroupper
               	movl	(%rdx,%rax,4), %esi
               	movq	$-0x1, %rdi
               	cmpl	$0xa, %eax
               	cmovlq	%rcx, %rdi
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
               	vzeroupper
               	leaq	<rip>, %rdx # <addr>
               	leaq	<rip>, %rax # <addr>
               	vmovups	(%rax), %ymm14
               	vmovups	%ymm14, (%rdx)
               	movq	0x20(%rax), %r10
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
               	leaq	%cs:(%rsp), %rcx
               	vxorps	%xmm14, %xmm14, %xmm14
               	vmovups	%ymm14, (%rcx)
               	vmovups	%ymm14, 0x20(%rcx)
               	movabsq	$0x101010101010101, %rax # imm = 0x101010101010101
               	movq	%rax, (%rsp)
               	movb	$0x1, 0x8(%rsp)
               	xorl	%eax, %eax
               	vzeroupper
               	cmpb	$0x1, (%rsp,%rax)
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x9, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	addq	$0x48, %rsp
               	retq
               	movl	$0x9, %eax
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
