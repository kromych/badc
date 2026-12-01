
large_aggregate_copy.x64:	file format elf64-x86-64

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

<check>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x1000, %rsp           # imm = 0x1000
               	movq	$0x0, (%rsp)
               	subq	$0x1000, %rsp           # imm = 0x1000
               	movq	$0x0, (%rsp)
               	subq	$0x330, %rsp            # imm = 0x330
               	xorl	%eax, %eax
               	movl	$0x2328, %ecx           # imm = 0x2328
               	cmpq	$0x40, %rcx
               	jl	<addr>
               	movq	%rcx, %rax
               	andq	$-0x20, %rax
               	leaq	-0x2330(%rbp), %rdx
               	xorl	%ecx, %ecx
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
               	movl	$0x20, %r11d
               	vmovd	%r11d, %xmm1
               	vpbroadcastb	%xmm1, %ymm1
               	movl	$0x7f, %r11d
               	vmovd	%r11d, %xmm2
               	vpbroadcastb	%xmm2, %ymm2
               	vpand	%ymm2, %ymm0, %ymm3
               	leaq	(%rdx,%rcx), %rsi
               	vmovups	%ymm3, (%rsi)
               	vpaddb	%ymm1, %ymm0, %ymm0
               	addq	$0x20, %rcx
               	cmpq	%rax, %rcx
               	jne	<addr>
               	cmpl	$0x2328, %eax           # imm = 0x2328
               	jge	<addr>
               	movq	%rax, %rdx
               	andq	$0x7f, %rdx
               	movb	%dl, -0x2330(%rbp,%rax)
               	incq	%rax
               	cmpl	$0x2328, %eax           # imm = 0x2328
               	jl	<addr>
               	movl	$0x4d2, -0x8(%rbp)      # imm = 0x4D2
               	movzbq	-0x2330(%rbp), %rax
               	movzbq	-0x330(%rbp), %rcx
               	movsbq	%al, %rax
               	testl	%eax, %eax
               	jne	<addr>
               	movsbq	%cl, %rax
               	testl	%eax, %eax
               	je	<addr>
               	movl	$0x3, %eax
               	vzeroupper
               	leave
               	retq
               	xorl	%eax, %eax
               	vzeroupper
               	leave
               	retq

<main>:
               	jmp	<addr>
