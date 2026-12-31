
simd_rows_fold_over_constants.x64:	file format elf64-x86-64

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
               	movl	<rip>, %eax # <addr>
               	vmovd	%eax, %xmm0
               	movl	<rip>, %eax # <addr>
               	vpinsrd	$0x1, %eax, %xmm0, %xmm0
               	movl	$0x7fff8000, %eax       # imm = 0x7FFF8000
               	vpinsrd	$0x2, %eax, %xmm0, %xmm0
               	movq	$-0x1, %rax
               	movapd	%xmm0, %xmm2
               	vpinsrd	$0x3, %eax, %xmm2, %xmm2
               	movl	<rip>, %eax # <addr>
               	subl	$0x12345677, %eax       # imm = 0x12345677
               	vpinsrw	$0x0, %eax, %xmm0, %xmm0
               	movq	$-0x2, %rax
               	vpinsrw	$0x1, %eax, %xmm0, %xmm0
               	movl	$0x3, %eax
               	vpinsrw	$0x2, %eax, %xmm0, %xmm0
               	movl	$0x7fff, %ecx           # imm = 0x7FFF
               	vpinsrw	$0x3, %ecx, %xmm0, %xmm0
               	movq	$-0x8000, %rcx          # imm = 0x8000
               	vpinsrw	$0x4, %ecx, %xmm0, %xmm0
               	movl	$0x6, %ecx
               	vpinsrw	$0x5, %ecx, %xmm0, %xmm0
               	movq	$-0x7, %rcx
               	vpinsrw	$0x6, %ecx, %xmm0, %xmm0
               	movl	$0x8, %ecx
               	movapd	%xmm0, %xmm1
               	vpinsrw	$0x7, %ecx, %xmm1, %xmm1
               	vpaddw	%xmm1, %xmm2, %xmm0
               	vmovq	%xmm0, %rcx
               	movabsq	$0x7899bce212325679, %r11 # imm = 0x7899BCE212325679
               	xorq	%r11, %rcx
               	vpextrq	$0x1, %xmm0, %rdx
               	movabsq	$0x7fff880050000, %r11  # imm = 0x7FFF880050000
               	xorq	%r11, %rdx
               	orq	%rdx, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movl	$0x1, %eax
               	retq
               	pextrw	$0x0, %xmm0, %ecx
               	cmpl	$0x5679, %ecx           # imm = 0x5679
               	jne	<addr>
               	pextrw	$0x3, %xmm0, %ecx
               	cmpl	$0x7899, %ecx           # imm = 0x7899
               	jne	<addr>
               	pextrw	$0x4, %xmm0, %ecx
               	testl	%ecx, %ecx
               	jne	<addr>
               	pextrw	$0x7, %xmm0, %ecx
               	cmpl	$0x7, %ecx
               	je	<addr>
               	movl	$0x65, %eax
               	retq
               	vpackssdw	%xmm1, %xmm2, %xmm0
               	vmovq	%xmm0, %rcx
               	movabsq	$-0x80007fff8001, %r11  # imm = 0xFFFF7FFF80007FFF
               	xorq	%r11, %rcx
               	vpextrq	$0x1, %xmm0, %rdx
               	movabsq	$0x7fff7fff7fff8000, %r11 # imm = 0x7FFF7FFF7FFF8000
               	xorq	%r11, %rdx
               	orq	%rdx, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movl	$0x2, %eax
               	retq
               	pextrw	$0x0, %xmm0, %ecx
               	cmpl	$0x7fff, %ecx           # imm = 0x7FFF
               	jne	<addr>
               	pextrw	$0x3, %xmm0, %ecx
               	cmpl	$0xffff, %ecx           # imm = 0xFFFF
               	jne	<addr>
               	pextrw	$0x4, %xmm0, %ecx
               	cmpl	$0x8000, %ecx           # imm = 0x8000
               	jne	<addr>
               	pextrw	$0x7, %xmm0, %ecx
               	cmpl	$0x7fff, %ecx           # imm = 0x7FFF
               	je	<addr>
               	movl	$0x66, %eax
               	retq
               	vpackuswb	%xmm1, %xmm2, %xmm0
               	vmovq	%xmm0, %rcx
               	movabsq	$0xff000000ffff, %r11   # imm = 0xFF000000FFFF
               	xorq	%r11, %rcx
               	vpextrq	$0x1, %xmm0, %rdx
               	movabsq	$0x8000600ff030001, %r11 # imm = 0x8000600FF030001
               	xorq	%r11, %rdx
               	orq	%rdx, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	retq
               	pextrw	$0x0, %xmm0, %eax
               	cmpl	$0xffff, %eax           # imm = 0xFFFF
               	jne	<addr>
               	pextrw	$0x3, %xmm0, %eax
               	testl	%eax, %eax
               	jne	<addr>
               	pextrw	$0x4, %xmm0, %eax
               	cmpl	$0x1, %eax
               	jne	<addr>
               	pextrw	$0x7, %xmm0, %eax
               	cmpl	$0x800, %eax            # imm = 0x800
               	je	<addr>
               	movl	$0x67, %eax
               	retq
               	vpmulhw	%xmm1, %xmm2, %xmm0
               	vmovq	%xmm0, %rax
               	movabsq	$-0x3b2000000010000, %r11 # imm = 0xFC4DFFFFFFFF0000
               	xorq	%r11, %rax
               	vpextrq	$0x1, %xmm0, %rcx
               	movabsq	$-0xfffffffdc000, %r11  # imm = 0xFFFF000000024000
               	xorq	%r11, %rcx
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x4, %eax
               	retq
               	pextrw	$0x0, %xmm0, %eax
               	testl	%eax, %eax
               	jne	<addr>
               	pextrw	$0x3, %xmm0, %eax
               	cmpl	$0xfc4d, %eax           # imm = 0xFC4D
               	jne	<addr>
               	pextrw	$0x4, %xmm0, %eax
               	cmpl	$0x4000, %eax           # imm = 0x4000
               	jne	<addr>
               	pextrw	$0x7, %xmm0, %eax
               	cmpl	$0xffff, %eax           # imm = 0xFFFF
               	je	<addr>
               	movl	$0x68, %eax
               	retq
               	pshufd	$0x1b, %xmm2, %xmm0     # xmm0 = xmm2[3,2,1,0]
               	vmovq	%xmm0, %rax
               	movabsq	$0x7fff8000ffffffff, %r11 # imm = 0x7FFF8000FFFFFFFF
               	xorq	%r11, %rax
               	vpextrq	$0x1, %xmm0, %rcx
               	movabsq	$0x12345678f89abcdf, %r11 # imm = 0x12345678F89ABCDF
               	xorq	%r11, %rcx
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x5, %eax
               	retq
               	pextrw	$0x0, %xmm0, %eax
               	cmpl	$0xffff, %eax           # imm = 0xFFFF
               	jne	<addr>
               	pextrw	$0x3, %xmm0, %eax
               	cmpl	$0x7fff, %eax           # imm = 0x7FFF
               	jne	<addr>
               	pextrw	$0x4, %xmm0, %eax
               	cmpl	$0xbcdf, %eax           # imm = 0xBCDF
               	jne	<addr>
               	pextrw	$0x7, %xmm0, %eax
               	cmpl	$0x1234, %eax           # imm = 0x1234
               	je	<addr>
               	movl	$0x69, %eax
               	retq
               	vpslld	$0x7, %xmm2, %xmm0
               	vmovq	%xmm0, %rax
               	movabsq	$0x4d5e6f801a2b3c00, %r11 # imm = 0x4D5E6F801A2B3C00
               	xorq	%r11, %rax
               	vpextrq	$0x1, %xmm0, %rcx
               	movabsq	$-0x7f00400000, %r11    # imm = 0xFFFFFF80FFC00000
               	xorq	%r11, %rcx
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x6, %eax
               	retq
               	pextrw	$0x0, %xmm0, %eax
               	cmpl	$0x3c00, %eax           # imm = 0x3C00
               	jne	<addr>
               	pextrw	$0x3, %xmm0, %eax
               	cmpl	$0x4d5e, %eax           # imm = 0x4D5E
               	jne	<addr>
               	pextrw	$0x4, %xmm0, %eax
               	testl	%eax, %eax
               	jne	<addr>
               	pextrw	$0x7, %xmm0, %eax
               	cmpl	$0xffff, %eax           # imm = 0xFFFF
               	je	<addr>
               	movl	$0x6a, %eax
               	retq
               	vpsraw	$0x3, %xmm1, %xmm0
               	vmovq	%xmm0, %rax
               	movabsq	$0xfff0000ffff0000, %r11 # imm = 0xFFF0000FFFF0000
               	xorq	%r11, %rax
               	vpextrq	$0x1, %xmm0, %rcx
               	movabsq	$0x1ffff0000f000, %r11  # imm = 0x1FFFF0000F000
               	xorq	%r11, %rcx
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x7, %eax
               	retq
               	pextrw	$0x0, %xmm0, %eax
               	testl	%eax, %eax
               	jne	<addr>
               	pextrw	$0x3, %xmm0, %eax
               	cmpl	$0xfff, %eax            # imm = 0xFFF
               	jne	<addr>
               	pextrw	$0x4, %xmm0, %eax
               	cmpl	$0xf000, %eax           # imm = 0xF000
               	jne	<addr>
               	pextrw	$0x7, %xmm0, %eax
               	cmpl	$0x1, %eax
               	je	<addr>
               	movl	$0x6b, %eax
               	retq
               	vpunpckhbw	%xmm1, %xmm2, %xmm0 # xmm0 = xmm2[8],xmm1[8],xmm2[9],xmm1[9],xmm2[10],xmm1[10],xmm2[11],xmm1[11],xmm2[12],xmm1[12],xmm2[13],xmm1[13],xmm2[14],xmm1[14],xmm2[15],xmm1[15]
               	vmovq	%xmm0, %rax
               	movabsq	$0x7f06ff80800000, %r11 # imm = 0x7F06FF80800000
               	xorq	%r11, %rax
               	vpextrq	$0x1, %xmm0, %rcx
               	movabsq	$0xff08fffffff9ff, %r11 # imm = 0xFF08FFFFFFF9FF
               	xorq	%r11, %rcx
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x8, %eax
               	retq
               	pextrw	$0x0, %xmm0, %eax
               	testl	%eax, %eax
               	jne	<addr>
               	pextrw	$0x3, %xmm0, %eax
               	cmpl	$0x7f, %eax
               	jne	<addr>
               	pextrw	$0x4, %xmm0, %eax
               	cmpl	$0xf9ff, %eax           # imm = 0xF9FF
               	jne	<addr>
               	pextrw	$0x7, %xmm0, %eax
               	cmpl	$0xff, %eax
               	je	<addr>
               	movl	$0x6c, %eax
               	retq
               	vpsadbw	%xmm1, %xmm2, %xmm0
               	vmovq	%xmm0, %rax
               	xorq	$0x4fa, %rax            # imm = 0x4FA
               	vpextrq	$0x1, %xmm0, %rcx
               	xorq	$0x374, %rcx            # imm = 0x374
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x9, %eax
               	retq
               	pextrw	$0x0, %xmm0, %eax
               	cmpl	$0x4fa, %eax            # imm = 0x4FA
               	jne	<addr>
               	pextrw	$0x3, %xmm0, %eax
               	testl	%eax, %eax
               	jne	<addr>
               	pextrw	$0x4, %xmm0, %eax
               	cmpl	$0x374, %eax            # imm = 0x374
               	jne	<addr>
               	pextrw	$0x7, %xmm0, %eax
               	testl	%eax, %eax
               	je	<addr>
               	movl	$0x6d, %eax
               	retq
               	pabsw	%xmm1, %xmm0
               	vmovq	%xmm0, %rax
               	movabsq	$0x7fff000300020001, %r11 # imm = 0x7FFF000300020001
               	xorq	%r11, %rax
               	vpextrq	$0x1, %xmm0, %rcx
               	movabsq	$0x8000700068000, %r11  # imm = 0x8000700068000
               	xorq	%r11, %rcx
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0xa, %eax
               	retq
               	pextrw	$0x0, %xmm0, %eax
               	cmpl	$0x1, %eax
               	jne	<addr>
               	pextrw	$0x3, %xmm0, %eax
               	cmpl	$0x7fff, %eax           # imm = 0x7FFF
               	jne	<addr>
               	pextrw	$0x4, %xmm0, %eax
               	cmpl	$0x8000, %eax           # imm = 0x8000
               	jne	<addr>
               	pextrw	$0x7, %xmm0, %eax
               	cmpl	$0x8, %eax
               	je	<addr>
               	movl	$0x6e, %eax
               	retq
               	vpmaddubsw	%xmm1, %xmm2, %xmm0
               	vmovq	%xmm0, %rax
               	movabsq	$0x7a6e029dff860078, %r11 # imm = 0x7A6E029DFF860078
               	xorq	%r11, %rax
               	vpextrq	$0x1, %xmm0, %rcx
               	movabsq	$0x7f8f80805fac000, %r11 # imm = 0x7F8F80805FAC000
               	xorq	%r11, %rcx
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0xb, %eax
               	retq
               	pextrw	$0x0, %xmm0, %eax
               	cmpl	$0x78, %eax
               	jne	<addr>
               	pextrw	$0x3, %xmm0, %eax
               	cmpl	$0x7a6e, %eax           # imm = 0x7A6E
               	jne	<addr>
               	pextrw	$0x4, %xmm0, %eax
               	cmpl	$0xc000, %eax           # imm = 0xC000
               	jne	<addr>
               	pextrw	$0x7, %xmm0, %eax
               	cmpl	$0x7f8, %eax            # imm = 0x7F8
               	je	<addr>
               	movl	$0x6f, %eax
               	retq
               	vpcmpgtd	%xmm1, %xmm2, %xmm0
               	vmovq	%xmm0, %rax
               	movl	$0xffffffff, %r11d      # imm = 0xFFFFFFFF
               	xorq	%r11, %rax
               	vpextrq	$0x1, %xmm0, %rcx
               	movl	$0xffffffff, %r11d      # imm = 0xFFFFFFFF
               	xorq	%r11, %rcx
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0xc, %eax
               	retq
               	pextrw	$0x0, %xmm0, %eax
               	cmpl	$0xffff, %eax           # imm = 0xFFFF
               	jne	<addr>
               	pextrw	$0x3, %xmm0, %eax
               	testl	%eax, %eax
               	jne	<addr>
               	pextrw	$0x4, %xmm0, %eax
               	cmpl	$0xffff, %eax           # imm = 0xFFFF
               	jne	<addr>
               	pextrw	$0x7, %xmm0, %eax
               	testl	%eax, %eax
               	je	<addr>
               	movl	$0x70, %eax
               	retq
               	vpalignr	$0x5, %xmm1, %xmm2, %xmm0 # xmm0 = xmm1[5,6,7,8,9,10,11,12,13,14,15],xmm2[0,1,2,3,4]
               	vmovq	%xmm0, %rax
               	movabsq	$-0x6fff97fff800100, %r11 # imm = 0xF9000680007FFF00
               	xorq	%r11, %rax
               	vpextrq	$0x1, %xmm0, %rcx
               	movabsq	$-0x20edcba987fff701, %r11 # imm = 0xDF123456780008FF
               	xorq	%r11, %rcx
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0xd, %eax
               	retq
               	pextrw	$0x0, %xmm0, %eax
               	cmpl	$0xff00, %eax           # imm = 0xFF00
               	jne	<addr>
               	pextrw	$0x3, %xmm0, %eax
               	cmpl	$0xf900, %eax           # imm = 0xF900
               	jne	<addr>
               	pextrw	$0x4, %xmm0, %eax
               	cmpl	$0x8ff, %eax            # imm = 0x8FF
               	jne	<addr>
               	pextrw	$0x7, %xmm0, %eax
               	cmpl	$0xdf12, %eax           # imm = 0xDF12
               	je	<addr>
               	movl	$0x71, %eax
               	retq
               	phminposuw	%xmm1, %xmm0
               	vmovq	%xmm0, %rax
               	xorq	$0x1, %rax
               	vpextrq	$0x1, %xmm0, %rcx
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0xe, %eax
               	retq
               	pextrw	$0x0, %xmm0, %eax
               	cmpl	$0x1, %eax
               	jne	<addr>
               	pextrw	$0x3, %xmm0, %eax
               	testl	%eax, %eax
               	jne	<addr>
               	pextrw	$0x4, %xmm0, %eax
               	testl	%eax, %eax
               	jne	<addr>
               	pextrw	$0x7, %xmm0, %eax
               	testl	%eax, %eax
               	je	<addr>
               	movl	$0x72, %eax
               	retq
               	vpackssdw	%xmm1, %xmm2, %xmm0
               	pextrw	$0x3, %xmm0, %eax
               	cmpl	$0xffff, %eax           # imm = 0xFFFF
               	je	<addr>
               	movl	$0xf, %eax
               	retq
               	xorl	%eax, %eax
               	retq
