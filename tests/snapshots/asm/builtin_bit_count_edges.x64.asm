
builtin_bit_count_edges.x64:	file format elf64-x86-64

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

<check32>:
               	subq	$0x18, %rsp
               	movq	%rdi, <rip> # <addr>
               	movq	<rip>, %rsi # <addr>
               	movq	%rdi, <rip> # <addr>
               	movq	<rip>, %r9 # <addr>
               	movl	%edi, %ecx
               	movl	$0x3f, %r11d
               	bsrl	%esi, %r8d
               	cmovel	%r11d, %r8d
               	xorl	$0x1f, %r8d
               	xorl	%eax, %eax
               	movl	$0x1f, %edx
               	subq	%rax, %rdx
               	shrxq	%rdx, %rcx, %rdx
               	testb	$0x1, %dl
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x20, %eax
               	jl	<addr>
               	cmpl	%eax, %r8d
               	je	<addr>
               	movl	$0x1, %eax
               	addq	$0x18, %rsp
               	retq
               	movl	$0x20, %r11d
               	bsfl	%esi, %r8d
               	cmovel	%r11d, %r8d
               	xorl	%eax, %eax
               	shrxq	%rax, %rcx, %rdx
               	testb	$0x1, %dl
               	jne	<addr>
               	incq	%rax
               	nopl	(%rax)
               	cmpl	$0x20, %eax
               	jl	<addr>
               	cmpl	%eax, %r8d
               	je	<addr>
               	movl	$0x2, %eax
               	addq	$0x18, %rsp
               	retq
               	popcntl	%esi, %r10d
               	xorl	%eax, %eax
               	movl	$0x20, %edx
               	vpxor	%xmm0, %xmm0, %xmm0
               	movl	$0x1, %r8d
               	movq	%r10, (%rsp)
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrq	$0x1, %r8, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x2, %r8d
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrq	$0x0, %r8, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x3, %r8d
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrq	$0x1, %r8, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x4, %r8d
               	vmovq	%r8, %xmm2
               	vpbroadcastq	%xmm2, %ymm2
               	vmovq	%rcx, %xmm3
               	vpbroadcastq	%xmm3, %ymm3
               	movl	$0x1, %r8d
               	vmovq	%r8, %xmm4
               	vpbroadcastq	%xmm4, %ymm4
               	vpxor	%xmm1, %xmm1, %xmm1
               	movq	(%rsp), %r10
               	vpsrlvq	%ymm0, %ymm3, %ymm5
               	vpand	%ymm4, %ymm5, %ymm5
               	vpaddq	%ymm5, %ymm1, %ymm1
               	vpaddq	%ymm2, %ymm0, %ymm0
               	addq	$0x4, %rax
               	nopw	(%rax,%rax)
               	cmpq	%rdx, %rax
               	jne	<addr>
               	vmovdqa	%xmm1, %xmm0
               	vextracti128	$0x1, %ymm1, %xmm1
               	vpaddq	%xmm1, %xmm0, %xmm0
               	vpsrldq	$0x8, %xmm0, %xmm1      # xmm1 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpaddq	%xmm1, %xmm0, %xmm0
               	vmovq	%xmm0, %rax
               	vzeroupper
               	cmpl	%eax, %r10d
               	je	<addr>
               	movl	$0x3, %eax
               	addq	$0x18, %rsp
               	retq
               	movl	%r9d, %r8d
               	shll	%r8d
               	xorl	%r9d, %r8d
               	orl	$0x1, %r8d
               	bsrl	%r8d, %r10d
               	xorl	$0x1f, %r10d
               	movq	%rcx, %r8
               	shrq	$0x1f, %r8
               	xorl	%eax, %eax
               	movl	$0x1e, %edx
               	subq	%rax, %rdx
               	shrxq	%rdx, %rcx, %rdx
               	andl	$0x1, %edx
               	cmpl	%r8d, %edx
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x1f, %eax
               	jl	<addr>
               	cmpl	%eax, %r10d
               	je	<addr>
               	movl	$0x4, %eax
               	addq	$0x18, %rsp
               	retq
               	movl	$0x20, %r11d
               	bsfl	%r9d, %eax
               	cmovel	%r11d, %eax
               	leal	0x1(%rax), %r8d
               	shrq	$0x5, %rax
               	decl	%eax
               	andl	%eax, %r8d
               	xorl	%eax, %eax
               	shrxq	%rax, %rcx, %rdx
               	nop
               	testb	$0x1, %dl
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x20, %eax
               	jl	<addr>
               	xorl	%edx, %edx
               	leaq	0x1(%rax), %r9
               	cmpl	$0x20, %eax
               	cmovneq	%r9, %rdx
               	cmpl	%edx, %r8d
               	je	<addr>
               	movl	$0x5, %eax
               	addq	$0x18, %rsp
               	retq
               	popcntl	%esi, %edx
               	andl	$0x1, %edx
               	xorl	%eax, %eax
               	movl	$0x20, %r8d
               	vpxor	%xmm0, %xmm0, %xmm0
               	movl	$0x1, %r9d
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrq	$0x1, %r9, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x2, %r9d
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrq	$0x0, %r9, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x3, %r9d
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrq	$0x1, %r9, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x4, %r11d
               	vmovq	%r11, %xmm2
               	vpbroadcastq	%xmm2, %ymm2
               	vmovq	%rcx, %xmm3
               	vpbroadcastq	%xmm3, %ymm3
               	movl	$0x1, %r11d
               	vmovq	%r11, %xmm4
               	vpbroadcastq	%xmm4, %ymm4
               	vpxor	%xmm1, %xmm1, %xmm1
               	vpsrlvq	%ymm0, %ymm3, %ymm5
               	vpand	%ymm4, %ymm5, %ymm5
               	vpaddq	%ymm5, %ymm1, %ymm1
               	vpaddq	%ymm2, %ymm0, %ymm0
               	addq	$0x4, %rax
               	cmpq	%r8, %rax
               	jne	<addr>
               	vmovdqa	%xmm1, %xmm0
               	vextracti128	$0x1, %ymm1, %xmm1
               	vpaddq	%xmm1, %xmm0, %xmm0
               	vpsrldq	$0x8, %xmm0, %xmm1      # xmm1 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpaddq	%xmm1, %xmm0, %xmm0
               	vmovq	%xmm0, %rax
               	vzeroupper
               	andl	$0x1, %eax
               	cmpl	%eax, %edx
               	je	<addr>
               	movl	$0x6, %eax
               	addq	$0x18, %rsp
               	retq
               	movq	%rdi, <rip> # <addr>
               	movq	<rip>, %rax # <addr>
               	movl	$0x3f, %r11d
               	bsrl	%eax, %r8d
               	cmovel	%r11d, %r8d
               	xorl	$0x1f, %r8d
               	xorl	%eax, %eax
               	movl	$0x1f, %edx
               	subq	%rax, %rdx
               	shrxq	%rdx, %rcx, %rdx
               	testb	$0x1, %dl
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x20, %eax
               	jl	<addr>
               	cmpl	%eax, %r8d
               	je	<addr>
               	movl	$0x7, %eax
               	addq	$0x18, %rsp
               	retq
               	movq	%rdi, <rip> # <addr>
               	movq	<rip>, %rax # <addr>
               	movl	$0x20, %r11d
               	bsfl	%eax, %r8d
               	cmovel	%r11d, %r8d
               	xorl	%eax, %eax
               	shrxq	%rax, %rcx, %rdx
               	testb	$0x1, %dl
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x20, %eax
               	jl	<addr>
               	cmpl	%eax, %r8d
               	je	<addr>
               	movl	$0x8, %eax
               	addq	$0x18, %rsp
               	retq
               	movq	%rdi, <rip> # <addr>
               	movq	<rip>, %rax # <addr>
               	popcntl	%eax, %r8d
               	xorl	%eax, %eax
               	movl	$0x20, %edx
               	vpxor	%xmm0, %xmm0, %xmm0
               	movl	$0x1, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrq	$0x1, %rdi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x2, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrq	$0x0, %rdi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x3, %edi
               	vmovaps	%ymm0, %ymm1
               	vextracti128	$0x1, %ymm1, %xmm15
               	vpinsrq	$0x1, %rdi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm1, %ymm1
               	movl	$0x4, %r11d
               	vmovq	%r11, %xmm2
               	vpbroadcastq	%xmm2, %ymm2
               	vmovq	%rcx, %xmm3
               	vpbroadcastq	%xmm3, %ymm3
               	movl	$0x1, %r11d
               	vmovq	%r11, %xmm4
               	vpbroadcastq	%xmm4, %ymm4
               	vpxor	%xmm0, %xmm0, %xmm0
               	vpsrlvq	%ymm1, %ymm3, %ymm5
               	vpand	%ymm4, %ymm5, %ymm5
               	vpaddq	%ymm5, %ymm0, %ymm0
               	vpaddq	%ymm2, %ymm1, %ymm1
               	addq	$0x4, %rax
               	cmpq	%rdx, %rax
               	jne	<addr>
               	vmovdqa	%xmm0, %xmm1
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpaddq	%xmm0, %xmm1, %xmm0
               	vpsrldq	$0x8, %xmm0, %xmm1      # xmm1 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpaddq	%xmm1, %xmm0, %xmm0
               	vmovq	%xmm0, %rax
               	vzeroupper
               	cmpl	%eax, %r8d
               	je	<addr>
               	movl	$0x9, %eax
               	addq	$0x18, %rsp
               	retq
               	movl	$0x3f, %r11d
               	bsrl	%esi, %eax
               	cmovel	%r11d, %eax
               	xorl	$0x1f, %eax
               	leal	-0x21(%rax), %edi
               	xorl	%eax, %eax
               	movl	$0x1f, %edx
               	subq	%rax, %rdx
               	shrxq	%rdx, %rcx, %rdx
               	testb	$0x1, %dl
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x20, %eax
               	jl	<addr>
               	subl	$0x21, %eax
               	cmpl	%eax, %edi
               	je	<addr>
               	movl	$0xa, %eax
               	addq	$0x18, %rsp
               	retq
               	movl	%esi, %eax
               	andl	$0xffff, %eax           # imm = 0xFFFF
               	popcntl	%eax, %r8d
               	movq	%rcx, %rdi
               	andq	$0xffff, %rdi           # imm = 0xFFFF
               	xorl	%eax, %eax
               	movl	$0x20, %edx
               	vpxor	%xmm0, %xmm0, %xmm0
               	movl	$0x1, %r9d
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrq	$0x1, %r9, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x2, %r9d
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrq	$0x0, %r9, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x3, %r9d
               	vmovaps	%ymm0, %ymm1
               	vextracti128	$0x1, %ymm1, %xmm15
               	vpinsrq	$0x1, %r9, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm1, %ymm1
               	movl	$0x4, %r11d
               	vmovq	%r11, %xmm2
               	vpbroadcastq	%xmm2, %ymm2
               	vmovq	%rdi, %xmm3
               	vpbroadcastq	%xmm3, %ymm3
               	movl	$0x1, %r11d
               	vmovq	%r11, %xmm4
               	vpbroadcastq	%xmm4, %ymm4
               	vpxor	%xmm0, %xmm0, %xmm0
               	vpsrlvq	%ymm1, %ymm3, %ymm5
               	vpand	%ymm4, %ymm5, %ymm5
               	vpaddq	%ymm5, %ymm0, %ymm0
               	vpaddq	%ymm2, %ymm1, %ymm1
               	addq	$0x4, %rax
               	cmpq	%rdx, %rax
               	jne	<addr>
               	vmovdqa	%xmm0, %xmm1
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpaddq	%xmm0, %xmm1, %xmm0
               	vpsrldq	$0x8, %xmm0, %xmm1      # xmm1 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpaddq	%xmm1, %xmm0, %xmm0
               	vmovq	%xmm0, %rax
               	vzeroupper
               	cmpl	%eax, %r8d
               	je	<addr>
               	movl	$0x19, %eax
               	addq	$0x18, %rsp
               	retq
               	movl	%esi, %eax
               	andl	$0xffff, %eax           # imm = 0xFFFF
               	movl	$0x3f, %r11d
               	bsrl	%eax, %r8d
               	cmovel	%r11d, %r8d
               	xorl	$0x1f, %r8d
               	movq	%rcx, %rdi
               	andq	$0xffff, %rdi           # imm = 0xFFFF
               	xorl	%eax, %eax
               	movl	$0x1f, %edx
               	subq	%rax, %rdx
               	shrxq	%rdx, %rdi, %rdx
               	nopl	(%rax,%rax)
               	testb	$0x1, %dl
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x20, %eax
               	jl	<addr>
               	cmpl	%eax, %r8d
               	je	<addr>
               	movl	$0x1a, %eax
               	addq	$0x18, %rsp
               	retq
               	movl	$0x3f, %r11d
               	bsrl	%esi, %eax
               	cmovel	%r11d, %eax
               	xorl	$0x1f, %eax
               	imulq	$0xf4240, %rax, %rax    # imm = 0xF4240
               	movl	$0x20, %r11d
               	bsfl	%esi, %edx
               	cmovel	%r11d, %edx
               	imulq	$0x3e8, %rdx, %rdx      # imm = 0x3E8
               	addq	%rdx, %rax
               	popcntl	%esi, %edx
               	leaq	(%rax,%rdx), %rsi
               	xorl	%eax, %eax
               	movl	$0x1f, %edx
               	subq	%rax, %rdx
               	shrxq	%rdx, %rcx, %rdx
               	testb	$0x1, %dl
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x20, %eax
               	jl	<addr>
               	imulq	$0xf4240, %rax, %rdi    # imm = 0xF4240
               	xorl	%eax, %eax
               	shrxq	%rax, %rcx, %rdx
               	nopl	(%rax)
               	testb	$0x1, %dl
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x20, %eax
               	jl	<addr>
               	imulq	$0x3e8, %rax, %rax      # imm = 0x3E8
               	addq	%rax, %rdi
               	xorl	%eax, %eax
               	movl	$0x20, %edx
               	vpxor	%xmm0, %xmm0, %xmm0
               	movl	$0x1, %r8d
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrq	$0x1, %r8, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x2, %r8d
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrq	$0x0, %r8, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x3, %r8d
               	vmovaps	%ymm0, %ymm1
               	vextracti128	$0x1, %ymm1, %xmm15
               	vpinsrq	$0x1, %r8, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm1, %ymm1
               	movl	$0x4, %r11d
               	vmovq	%r11, %xmm2
               	vpbroadcastq	%xmm2, %ymm2
               	vmovq	%rcx, %xmm3
               	vpbroadcastq	%xmm3, %ymm3
               	movl	$0x1, %r11d
               	vmovq	%r11, %xmm4
               	vpbroadcastq	%xmm4, %ymm4
               	vpxor	%xmm0, %xmm0, %xmm0
               	vpsrlvq	%ymm1, %ymm3, %ymm5
               	vpand	%ymm4, %ymm5, %ymm5
               	vpaddq	%ymm5, %ymm0, %ymm0
               	vpaddq	%ymm2, %ymm1, %ymm1
               	addq	$0x4, %rax
               	cmpq	%rdx, %rax
               	jne	<addr>
               	vmovdqa	%xmm0, %xmm1
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpaddq	%xmm0, %xmm1, %xmm0
               	vpsrldq	$0x8, %xmm0, %xmm1      # xmm1 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpaddq	%xmm1, %xmm0, %xmm0
               	vmovq	%xmm0, %rax
               	vzeroupper
               	movslq	%eax, %rax
               	addq	%rdi, %rax
               	cmpq	%rax, %rsi
               	je	<addr>
               	movl	$0x1d, %eax
               	addq	$0x18, %rsp
               	retq
               	xorl	%eax, %eax
               	addq	$0x18, %rsp
               	retq

<check64>:
               	movq	%rdi, <rip> # <addr>
               	movq	<rip>, %rdx # <addr>
               	movq	%rdi, <rip> # <addr>
               	movq	<rip>, %r8 # <addr>
               	movl	$0x7f, %r11d
               	bsrq	%rdx, %rsi
               	cmovel	%r11d, %esi
               	xorl	$0x3f, %esi
               	xorl	%eax, %eax
               	movl	$0x3f, %ecx
               	subq	%rax, %rcx
               	shrxq	%rcx, %rdi, %rcx
               	nopl	(%rax)
               	testb	$0x1, %cl
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x40, %eax
               	jl	<addr>
               	cmpl	%eax, %esi
               	je	<addr>
               	movl	$0xb, %eax
               	retq
               	movl	$0x40, %r11d
               	bsfq	%rdx, %rsi
               	cmovel	%r11d, %esi
               	xorl	%eax, %eax
               	shrxq	%rax, %rdi, %rcx
               	testb	$0x1, %cl
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x40, %eax
               	jl	<addr>
               	cmpl	%eax, %esi
               	je	<addr>
               	movl	$0xc, %eax
               	retq
               	popcntq	%rdx, %r9
               	xorl	%eax, %eax
               	movl	$0x40, %ecx
               	vpxor	%xmm0, %xmm0, %xmm0
               	movl	$0x1, %esi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrq	$0x1, %rsi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x2, %esi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrq	$0x0, %rsi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x3, %esi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrq	$0x1, %rsi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x4, %r11d
               	vmovq	%r11, %xmm2
               	vpbroadcastq	%xmm2, %ymm2
               	vmovq	%rdi, %xmm3
               	vpbroadcastq	%xmm3, %ymm3
               	movl	$0x1, %r11d
               	vmovq	%r11, %xmm4
               	vpbroadcastq	%xmm4, %ymm4
               	vpxor	%xmm1, %xmm1, %xmm1
               	vpsrlvq	%ymm0, %ymm3, %ymm5
               	vpand	%ymm4, %ymm5, %ymm5
               	vpaddq	%ymm5, %ymm1, %ymm1
               	vpaddq	%ymm2, %ymm0, %ymm0
               	addq	$0x4, %rax
               	nopl	(%rax,%rax)
               	cmpq	%rcx, %rax
               	jne	<addr>
               	vmovdqa	%xmm1, %xmm0
               	vextracti128	$0x1, %ymm1, %xmm1
               	vpaddq	%xmm1, %xmm0, %xmm0
               	vpsrldq	$0x8, %xmm0, %xmm1      # xmm1 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpaddq	%xmm1, %xmm0, %xmm0
               	vmovq	%xmm0, %rax
               	vzeroupper
               	cmpl	%eax, %r9d
               	je	<addr>
               	movl	$0xd, %eax
               	retq
               	movq	%r8, %r11
               	shlq	%r11
               	xorq	%r8, %r11
               	orq	$0x1, %r11
               	bsrq	%r11, %r9
               	xorl	$0x3f, %r9d
               	movq	%rdi, %rsi
               	shrq	$0x3f, %rsi
               	xorl	%eax, %eax
               	movl	$0x3e, %ecx
               	subq	%rax, %rcx
               	shrxq	%rcx, %rdi, %rcx
               	andl	$0x1, %ecx
               	nopl	(%rax)
               	cmpl	%esi, %ecx
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x3f, %eax
               	jl	<addr>
               	cmpl	%eax, %r9d
               	je	<addr>
               	movl	$0xe, %eax
               	retq
               	movl	$0x40, %r11d
               	bsfq	%r8, %rax
               	cmovel	%r11d, %eax
               	leal	0x1(%rax), %esi
               	shrq	$0x6, %rax
               	decl	%eax
               	andl	%eax, %esi
               	xorl	%eax, %eax
               	shrxq	%rax, %rdi, %rcx
               	nopw	(%rax,%rax)
               	testb	$0x1, %cl
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x40, %eax
               	jl	<addr>
               	xorl	%ecx, %ecx
               	leaq	0x1(%rax), %r8
               	cmpl	$0x40, %eax
               	cmovneq	%r8, %rcx
               	cmpl	%ecx, %esi
               	je	<addr>
               	movl	$0xf, %eax
               	retq
               	popcntq	%rdx, %rcx
               	andl	$0x1, %ecx
               	xorl	%eax, %eax
               	movl	$0x40, %esi
               	vpxor	%xmm0, %xmm0, %xmm0
               	movl	$0x1, %r8d
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrq	$0x1, %r8, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x2, %r8d
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrq	$0x0, %r8, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x3, %r8d
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrq	$0x1, %r8, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x4, %r11d
               	vmovq	%r11, %xmm2
               	vpbroadcastq	%xmm2, %ymm2
               	vmovq	%rdi, %xmm3
               	vpbroadcastq	%xmm3, %ymm3
               	movl	$0x1, %r11d
               	vmovq	%r11, %xmm4
               	vpbroadcastq	%xmm4, %ymm4
               	vpxor	%xmm1, %xmm1, %xmm1
               	vpsrlvq	%ymm0, %ymm3, %ymm5
               	vpand	%ymm4, %ymm5, %ymm5
               	vpaddq	%ymm5, %ymm1, %ymm1
               	vpaddq	%ymm2, %ymm0, %ymm0
               	addq	$0x4, %rax
               	cmpq	%rsi, %rax
               	jne	<addr>
               	vmovdqa	%xmm1, %xmm0
               	vextracti128	$0x1, %ymm1, %xmm1
               	vpaddq	%xmm1, %xmm0, %xmm0
               	vpsrldq	$0x8, %xmm0, %xmm1      # xmm1 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpaddq	%xmm1, %xmm0, %xmm0
               	vmovq	%xmm0, %rax
               	vzeroupper
               	andl	$0x1, %eax
               	cmpl	%eax, %ecx
               	je	<addr>
               	movl	$0x10, %eax
               	retq
               	movl	$0x40, %r11d
               	bsfq	%rdx, %rax
               	cmovel	%r11d, %eax
               	leal	-0x41(%rax), %esi
               	xorl	%eax, %eax
               	shrxq	%rax, %rdi, %rcx
               	testb	$0x1, %cl
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x40, %eax
               	jl	<addr>
               	subl	$0x41, %eax
               	cmpl	%eax, %esi
               	je	<addr>
               	movl	$0x11, %eax
               	retq
               	movl	%edx, %eax
               	popcntq	%rax, %r8
               	movl	%edi, %esi
               	xorl	%eax, %eax
               	movl	$0x40, %ecx
               	vpxor	%xmm0, %xmm0, %xmm0
               	movl	$0x1, %r9d
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrq	$0x1, %r9, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x2, %r9d
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrq	$0x0, %r9, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x3, %r9d
               	vmovaps	%ymm0, %ymm1
               	vextracti128	$0x1, %ymm1, %xmm15
               	vpinsrq	$0x1, %r9, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm1, %ymm1
               	movl	$0x4, %r11d
               	vmovq	%r11, %xmm2
               	vpbroadcastq	%xmm2, %ymm2
               	vmovq	%rsi, %xmm3
               	vpbroadcastq	%xmm3, %ymm3
               	movl	$0x1, %r11d
               	vmovq	%r11, %xmm4
               	vpbroadcastq	%xmm4, %ymm4
               	vpxor	%xmm0, %xmm0, %xmm0
               	vpsrlvq	%ymm1, %ymm3, %ymm5
               	vpand	%ymm4, %ymm5, %ymm5
               	vpaddq	%ymm5, %ymm0, %ymm0
               	vpaddq	%ymm2, %ymm1, %ymm1
               	addq	$0x4, %rax
               	cmpq	%rcx, %rax
               	jne	<addr>
               	vmovdqa	%xmm0, %xmm1
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpaddq	%xmm0, %xmm1, %xmm0
               	vpsrldq	$0x8, %xmm0, %xmm1      # xmm1 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpaddq	%xmm1, %xmm0, %xmm0
               	vmovq	%xmm0, %rax
               	vzeroupper
               	cmpl	%eax, %r8d
               	je	<addr>
               	movl	$0x1b, %eax
               	retq
               	movabsq	$0x100000000, %rax      # imm = 0x100000000
               	orq	%rdx, %rax
               	bsrq	%rax, %r8
               	xorl	$0x3f, %r8d
               	movabsq	$0x100000000, %rsi      # imm = 0x100000000
               	orq	%rdi, %rsi
               	xorl	%eax, %eax
               	movl	$0x3f, %ecx
               	subq	%rax, %rcx
               	shrxq	%rcx, %rsi, %rcx
               	testb	$0x1, %cl
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x40, %eax
               	jl	<addr>
               	cmpl	%eax, %r8d
               	je	<addr>
               	movl	$0x1c, %eax
               	retq
               	movl	$0x7f, %r11d
               	bsrq	%rdx, %rax
               	cmovel	%r11d, %eax
               	xorl	$0x3f, %eax
               	imulq	$0xf4240, %rax, %rax    # imm = 0xF4240
               	movl	$0x40, %r11d
               	bsfq	%rdx, %rcx
               	cmovel	%r11d, %ecx
               	imulq	$0x3e8, %rcx, %rcx      # imm = 0x3E8
               	addq	%rcx, %rax
               	popcntq	%rdx, %rcx
               	leaq	(%rax,%rcx), %rsi
               	xorl	%eax, %eax
               	movl	$0x3f, %ecx
               	subq	%rax, %rcx
               	shrxq	%rcx, %rdi, %rcx
               	testb	$0x1, %cl
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x40, %eax
               	jl	<addr>
               	imulq	$0xf4240, %rax, %rdx    # imm = 0xF4240
               	xorl	%eax, %eax
               	shrxq	%rax, %rdi, %rcx
               	testb	$0x1, %cl
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x40, %eax
               	jl	<addr>
               	imulq	$0x3e8, %rax, %rax      # imm = 0x3E8
               	leaq	(%rdx,%rax), %r8
               	xorl	%eax, %eax
               	movl	$0x40, %ecx
               	vpxor	%xmm0, %xmm0, %xmm0
               	movl	$0x1, %edx
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrq	$0x1, %rdx, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x2, %edx
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrq	$0x0, %rdx, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x3, %edx
               	vmovaps	%ymm0, %ymm1
               	vextracti128	$0x1, %ymm1, %xmm15
               	vpinsrq	$0x1, %rdx, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm1, %ymm1
               	movl	$0x4, %r11d
               	vmovq	%r11, %xmm2
               	vpbroadcastq	%xmm2, %ymm2
               	vmovq	%rdi, %xmm3
               	vpbroadcastq	%xmm3, %ymm3
               	movl	$0x1, %r11d
               	vmovq	%r11, %xmm4
               	vpbroadcastq	%xmm4, %ymm4
               	vpxor	%xmm0, %xmm0, %xmm0
               	vpsrlvq	%ymm1, %ymm3, %ymm5
               	vpand	%ymm4, %ymm5, %ymm5
               	vpaddq	%ymm5, %ymm0, %ymm0
               	vpaddq	%ymm2, %ymm1, %ymm1
               	addq	$0x4, %rax
               	cmpq	%rcx, %rax
               	jne	<addr>
               	vmovdqa	%xmm0, %xmm1
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpaddq	%xmm0, %xmm1, %xmm0
               	vpsrldq	$0x8, %xmm0, %xmm1      # xmm1 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpaddq	%xmm1, %xmm0, %xmm0
               	vmovq	%xmm0, %rax
               	vzeroupper
               	movslq	%eax, %rax
               	addq	%r8, %rax
               	cmpq	%rax, %rsi
               	je	<addr>
               	movl	$0x1e, %eax
               	retq
               	xorl	%eax, %eax
               	retq

<check_long>:
               	movq	%rdi, <rip> # <addr>
               	movq	<rip>, %rdx # <addr>
               	movq	%rdi, <rip> # <addr>
               	movq	<rip>, %r8 # <addr>
               	movl	$0x7f, %r11d
               	bsrq	%rdx, %rsi
               	cmovel	%r11d, %esi
               	xorl	$0x3f, %esi
               	xorl	%eax, %eax
               	movl	$0x3f, %ecx
               	subq	%rax, %rcx
               	shrxq	%rcx, %rdi, %rcx
               	nopl	(%rax)
               	testb	$0x1, %cl
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x40, %eax
               	jl	<addr>
               	cmpl	%eax, %esi
               	je	<addr>
               	movl	$0x12, %eax
               	retq
               	movl	$0x40, %r11d
               	bsfq	%rdx, %rsi
               	cmovel	%r11d, %esi
               	xorl	%eax, %eax
               	shrxq	%rax, %rdi, %rcx
               	testb	$0x1, %cl
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x40, %eax
               	jl	<addr>
               	cmpl	%eax, %esi
               	je	<addr>
               	movl	$0x13, %eax
               	retq
               	popcntq	%rdx, %r9
               	xorl	%eax, %eax
               	movl	$0x40, %ecx
               	vpxor	%xmm0, %xmm0, %xmm0
               	movl	$0x1, %esi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrq	$0x1, %rsi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x2, %esi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrq	$0x0, %rsi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x3, %esi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrq	$0x1, %rsi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x4, %r11d
               	vmovq	%r11, %xmm2
               	vpbroadcastq	%xmm2, %ymm2
               	vmovq	%rdi, %xmm3
               	vpbroadcastq	%xmm3, %ymm3
               	movl	$0x1, %r11d
               	vmovq	%r11, %xmm4
               	vpbroadcastq	%xmm4, %ymm4
               	vpxor	%xmm1, %xmm1, %xmm1
               	vpsrlvq	%ymm0, %ymm3, %ymm5
               	vpand	%ymm4, %ymm5, %ymm5
               	vpaddq	%ymm5, %ymm1, %ymm1
               	vpaddq	%ymm2, %ymm0, %ymm0
               	addq	$0x4, %rax
               	nopl	(%rax,%rax)
               	cmpq	%rcx, %rax
               	jne	<addr>
               	vmovdqa	%xmm1, %xmm0
               	vextracti128	$0x1, %ymm1, %xmm1
               	vpaddq	%xmm1, %xmm0, %xmm0
               	vpsrldq	$0x8, %xmm0, %xmm1      # xmm1 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpaddq	%xmm1, %xmm0, %xmm0
               	vmovq	%xmm0, %rax
               	vzeroupper
               	cmpl	%eax, %r9d
               	je	<addr>
               	movl	$0x14, %eax
               	retq
               	movq	%r8, %r11
               	shlq	%r11
               	xorq	%r8, %r11
               	orq	$0x1, %r11
               	bsrq	%r11, %r9
               	xorl	$0x3f, %r9d
               	movq	%rdi, %rsi
               	shrq	$0x3f, %rsi
               	xorl	%eax, %eax
               	movl	$0x3e, %ecx
               	subq	%rax, %rcx
               	shrxq	%rcx, %rdi, %rcx
               	andl	$0x1, %ecx
               	nopl	(%rax)
               	cmpl	%esi, %ecx
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x3f, %eax
               	jl	<addr>
               	cmpl	%eax, %r9d
               	je	<addr>
               	movl	$0x15, %eax
               	retq
               	movl	$0x40, %r11d
               	bsfq	%r8, %rax
               	cmovel	%r11d, %eax
               	leal	0x1(%rax), %esi
               	shrq	$0x6, %rax
               	decl	%eax
               	andl	%eax, %esi
               	xorl	%eax, %eax
               	shrxq	%rax, %rdi, %rcx
               	nopw	(%rax,%rax)
               	testb	$0x1, %cl
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x40, %eax
               	jl	<addr>
               	xorl	%ecx, %ecx
               	leaq	0x1(%rax), %r8
               	cmpl	$0x40, %eax
               	cmovneq	%r8, %rcx
               	cmpl	%ecx, %esi
               	je	<addr>
               	movl	$0x16, %eax
               	retq
               	popcntq	%rdx, %rcx
               	andl	$0x1, %ecx
               	xorl	%eax, %eax
               	movl	$0x40, %edx
               	vpxor	%xmm0, %xmm0, %xmm0
               	movl	$0x1, %esi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrq	$0x1, %rsi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x2, %esi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrq	$0x0, %rsi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x3, %esi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrq	$0x1, %rsi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x4, %r11d
               	vmovq	%r11, %xmm2
               	vpbroadcastq	%xmm2, %ymm2
               	vmovq	%rdi, %xmm3
               	vpbroadcastq	%xmm3, %ymm3
               	movl	$0x1, %r11d
               	vmovq	%r11, %xmm4
               	vpbroadcastq	%xmm4, %ymm4
               	vpxor	%xmm1, %xmm1, %xmm1
               	vpsrlvq	%ymm0, %ymm3, %ymm5
               	vpand	%ymm4, %ymm5, %ymm5
               	vpaddq	%ymm5, %ymm1, %ymm1
               	vpaddq	%ymm2, %ymm0, %ymm0
               	addq	$0x4, %rax
               	nop
               	cmpq	%rdx, %rax
               	jne	<addr>
               	vmovdqa	%xmm1, %xmm0
               	vextracti128	$0x1, %ymm1, %xmm1
               	vpaddq	%xmm1, %xmm0, %xmm0
               	vpsrldq	$0x8, %xmm0, %xmm1      # xmm1 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpaddq	%xmm1, %xmm0, %xmm0
               	vmovq	%xmm0, %rax
               	vzeroupper
               	andl	$0x1, %eax
               	cmpl	%eax, %ecx
               	je	<addr>
               	movl	$0x17, %eax
               	retq
               	xorl	%eax, %eax
               	retq

<main>:
               	pushq	%r14
               	pushq	%rbp
               	pushq	%rbx
               	xorl	%edi, %edi
               	callq	<addr>
               	testl	%eax, %eax
               	jne	<addr>
               	xorl	%edi, %edi
               	callq	<addr>
               	testl	%eax, %eax
               	jne	<addr>
               	xorl	%edi, %edi
               	callq	<addr>
               	testl	%eax, %eax
               	jne	<addr>
               	movq	$-0x1, %rdi
               	callq	<addr>
               	testl	%eax, %eax
               	jne	<addr>
               	movq	$-0x1, %rdi
               	callq	<addr>
               	testl	%eax, %eax
               	jne	<addr>
               	movq	$-0x1, %rdi
               	callq	<addr>
               	xorl	%ebx, %ebx
               	jmp	<addr>
               	incq	%rbx
               	nopl	(%rax,%rax)
               	testl	%eax, %eax
               	jne	<addr>
               	cmpl	$0x40, %ebx
               	jge	<addr>
               	movl	$0x1, %eax
               	shlxq	%rbx, %rax, %rbp
               	movq	%rbp, %rdi
               	nop
               	callq	<addr>
               	testl	%eax, %eax
               	jne	<addr>
               	movq	%rbp, %rdi
               	callq	<addr>
               	testl	%eax, %eax
               	jne	<addr>
               	movq	%rbp, %rdi
               	callq	<addr>
               	nopl	(%rax)
               	testl	%eax, %eax
               	jne	<addr>
               	leaq	-0x1(%rbp), %r14
               	movq	%r14, %rdi
               	callq	<addr>
               	testl	%eax, %eax
               	jne	<addr>
               	movq	%r14, %rdi
               	callq	<addr>
               	nopl	(%rax)
               	testl	%eax, %eax
               	jne	<addr>
               	movq	%r14, %rdi
               	callq	<addr>
               	testl	%eax, %eax
               	jne	<addr>
               	movq	%rbp, %r14
               	negq	%r14
               	movq	%r14, %rdi
               	callq	<addr>
               	nop
               	testl	%eax, %eax
               	jne	<addr>
               	movq	%r14, %rdi
               	callq	<addr>
               	testl	%eax, %eax
               	jne	<addr>
               	movq	%r14, %rdi
               	callq	<addr>
               	nopl	(%rax,%rax)
               	testl	%eax, %eax
               	jne	<addr>
               	movabsq	$-0x8000000000000000, %r11 # imm = 0x8000000000000000
               	orq	%r11, %rbp
               	movq	%rbp, %rdi
               	callq	<addr>
               	nopl	(%rax)
               	testl	%eax, %eax
               	jne	<addr>
               	movq	%rbp, %rdi
               	callq	<addr>
               	testl	%eax, %eax
               	jne	<addr>
               	movq	%rbp, %rdi
               	callq	<addr>
               	nopl	(%rax)
               	jmp	<addr>
               	xorl	%ebx, %ebx
               	jmp	<addr>
               	incq	%rbx
               	testl	%eax, %eax
               	jne	<addr>
               	cmpl	$0xa, %ebx
               	jae	<addr>
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%rbx,8), %rbp
               	movq	%rbp, %rdi
               	callq	<addr>
               	testl	%eax, %eax
               	jne	<addr>
               	movq	%rbp, %rdi
               	callq	<addr>
               	testl	%eax, %eax
               	jne	<addr>
               	movq	%rbp, %rdi
               	nopl	(%rax,%rax)
               	callq	<addr>
               	jmp	<addr>
               	testl	%eax, %eax
               	je	<addr>
               	popq	%rbx
               	popq	%rbp
               	popq	%r14
               	retq
               	xorl	%esi, %esi
               	movl	$0x1, %eax
               	shlxq	%rsi, %rax, %rax
               	movq	%rax, <rip> # <addr>
               	movq	<rip>, %rdi # <addr>
               	movl	%edi, %edx
               	orq	$0x1, %rdx
               	bsfl	%edx, %eax
               	testl	%eax, %eax
               	jne	<addr>
               	bsrl	%edx, %r8d
               	xorl	$0x1f, %r8d
               	xorl	%eax, %eax
               	movl	$0x1f, %ecx
               	subq	%rax, %rcx
               	shrxq	%rcx, %rdx, %rcx
               	testb	$0x1, %cl
               	jne	<addr>
               	incq	%rax
               	nopw	(%rax,%rax)
               	cmpl	$0x20, %eax
               	jl	<addr>
               	cmpl	%eax, %r8d
               	jne	<addr>
               	movq	%rdi, %rdx
               	orq	$0x1, %rdx
               	bsfq	%rdx, %rax
               	nopl	(%rax)
               	testl	%eax, %eax
               	jne	<addr>
               	bsrq	%rdx, %rdi
               	xorl	$0x3f, %edi
               	xorl	%eax, %eax
               	movl	$0x3f, %ecx
               	subq	%rax, %rcx
               	shrxq	%rcx, %rdx, %rcx
               	nop
               	testb	$0x1, %cl
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x40, %eax
               	jl	<addr>
               	cmpl	%eax, %edi
               	jne	<addr>
               	incq	%rsi
               	cmpl	$0x40, %esi
               	jl	<addr>
               	xorl	%eax, %eax
               	movq	%rax, %rcx
               	movq	$-0x1, %rdx
               	shrxq	%rax, %rdx, %rdx
               	movq	%rdx, <rip> # <addr>
               	movq	<rip>, %rdx # <addr>
               	popcntq	%rdx, %rdx
               	addq	%rdx, %rcx
               	incq	%rax
               	cmpl	$0x40, %eax
               	jl	<addr>
               	cmpq	$0x820, %rcx            # imm = 0x820
               	je	<addr>
               	movl	$0x18, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r14
               	retq
               	xorl	%eax, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r14
               	retq
               	movl	$0x1c, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r14
               	retq
               	movl	$0x1b, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r14
               	retq
               	movl	$0x1a, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r14
               	retq
               	movl	$0x19, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r14
               	retq
